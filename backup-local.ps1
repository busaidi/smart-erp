param([string]$PgBin='C:\Program Files\PostgreSQL\18\bin',[string]$TestMigrationBinary)
$ErrorActionPreference='Stop'
$uri=[uri]((Get-Content "$PSScriptRoot\.env" | Where-Object {$_ -match '^DATABASE_URL='}) -replace '^DATABASE_URL=','').Trim('"')
if ($uri.Host -notin '127.0.0.1','localhost' -or $uri.Port -lt 1) { throw 'Expected an explicit local PostgreSQL endpoint.' }
$login=$uri.UserInfo.Split(':',2)
$env:PGHOST=$uri.Host
$env:PGPORT=$uri.Port
$env:PGUSER=[uri]::UnescapeDataString($login[0])
if ($login.Count -gt 1) { $env:PGPASSWORD=[uri]::UnescapeDataString($login[1]) }
$db=$uri.AbsolutePath.TrimStart('/')
if ($db -notmatch '^[a-zA-Z0-9_]+$') { throw 'Invalid database name.' }
$test='erp_restore_'+[guid]::NewGuid().ToString('N')
$dir=Join-Path $env:LOCALAPPDATA "ERP-backups\$db-$(Get-Date -Format yyyyMMdd-HHmmss)"
New-Item -ItemType Directory -Path $dir | Out-Null
function Run-Pg($program) {
    & "$PgBin\$program.exe" @args
    if ($LASTEXITCODE -ne 0) { throw "$program failed" }
}
function Read-Balances($database) {
    Run-Pg psql -X -w -At -v ON_ERROR_STOP=1 -d $database -c @'
SELECT (SELECT count(*) FROM users), (SELECT count(*) FROM roles),
 (SELECT count(*) FROM sales_orders), (SELECT count(*) FROM purchase_orders),
 (SELECT count(*) FROM inventory_items), (SELECT round(coalesce(sum(quantity),0)::numeric,6) FROM inventory_items),
 (SELECT round(coalesce(sum(quantity*unit_cost),0)::numeric,3) FROM inventory_items),
 (SELECT count(*) FROM journal_entries),
 (SELECT coalesce(sum(debit),0) FROM journal_entry_lines),
 (SELECT coalesce(sum(credit),0) FROM journal_entry_lines);
'@
}
$baseline=Read-Balances $db
$baseline | Set-Content "$dir\balances.txt"
Run-Pg pg_dump -w -Fc -f "$dir\database.dump" $db
Copy-Item "$PSScriptRoot\storage\app" "$dir\app" -Recurse -Force
Run-Pg createdb -w -T template0 $test
try {
    Run-Pg pg_restore -w --exit-on-error --no-owner --no-privileges -d $test "$dir\database.dump"
    if ((Read-Balances $test) -ne $baseline) { throw 'Restore balance mismatch.' }
    if ($TestMigrationBinary) {
        $restored=[UriBuilder]::new($uri)
        $restored.Path="/$test"
        $env:DATABASE_URL=$restored.Uri.AbsoluteUri
        & $TestMigrationBinary migrate
        if ($LASTEXITCODE -or (Read-Balances $test) -ne $baseline) { throw 'Migration rehearsal failed.' }
        $differences=Run-Pg psql -X -w -At -v ON_ERROR_STOP=1 -d $test -c @'
SELECT count(*) FROM inventory_items i
LEFT JOIN (SELECT item_id, sum(quantity) AS actual FROM stock_balances GROUP BY item_id) b ON b.item_id=i.id
WHERE b.actual IS DISTINCT FROM i.quantity;
'@
        if ($differences -ne '0') { throw 'Warehouse balances do not match inventory items.' }
        'Migration rehearsal passed.'
    }
    "Restore and balance check passed: $dir"
} finally {
    Run-Pg dropdb -w $test
}

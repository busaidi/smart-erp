param([Parameter(Mandatory)][string]$Binary,[switch]$Browser,[ValidateSet("journey","races","finance")][string]$Suite="journey")
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$uri=[uri]((Get-Content "$root\.env" | Where-Object {$_ -match '^DATABASE_URL='}) -replace '^DATABASE_URL=','').Trim('"')
if ($uri.Host -ne '127.0.0.1' -or $uri.Port -lt 1) { throw 'Local PostgreSQL required.' }
$login=$uri.UserInfo.Split(':',2)
$env:PGHOST=$uri.Host
$env:PGPORT=$uri.Port
$env:PGUSER=$login[0]
$env:PGPASSWORD=[uri]::UnescapeDataString($login[1])
$pg='C:\Program Files\PostgreSQL\18\bin'
function Sql($statement,$db='postgres'){
    $statement | & "$pg\psql.exe" -X -w -At -v ON_ERROR_STOP=1 -d $db
    if ($LASTEXITCODE) { throw 'Test database operation failed.' }
}
$code='test_'+[guid]::NewGuid().ToString('N').Substring(0,16)
$db="erp_$code"
$homeDir=Join-Path $env:LOCALAPPDATA "ERP-companies\$code"
if (Test-Path $homeDir) { throw 'Test path already exists.' }
$password=[guid]::NewGuid().ToString('N')
Sql "CREATE ROLE $db LOGIN PASSWORD '$password'"
try {
    Sql "CREATE DATABASE $db OWNER $db TEMPLATE template0"
    try {
        $env:ERP_COMPANY_DATABASE_URL="postgres://${db}:${password}@127.0.0.1:$($uri.Port)/$db"
        & powershell -NoProfile -ExecutionPolicy Bypass -File "$root\company-instance.ps1" -Code $code -Binary $Binary -Port 8098 -Initialize
        if ($LASTEXITCODE) { throw 'Company provisioning failed.' }
        $result=Sql "SELECT (SELECT count(*) FROM users),(SELECT count(*) FROM journal_entries),(SELECT count(*) FROM inventory_items),(SELECT count(*) FROM company_settings),(SELECT count(*) FROM document_numbers)" $db
        if ($result -ne '1|0|0|1|2') { throw 'Unexpected company records.' }
        if ((Sql "SELECT count(*) FROM users WHERE email='admin@example.test' AND role='admin' AND NOT disabled" $db) -ne '1') { throw 'Missing initial administrator.' }
        $source=$uri.AbsolutePath.TrimStart('/')
        if ((Sql "SELECT has_table_privilege('$db','users','SELECT') OR has_table_privilege('$db','journal_entries','SELECT')" $source) -ne 'f') {throw 'Company login can read the existing company.'}
        'Company isolation verified.'
        if($Browser -or $Suite -ne 'journey'){
            $env:APP_BASE_PATH=$homeDir
            $env:APP_URL='http://127.0.0.1:8098'
            $env:SERVER_HOST='127.0.0.1'
            $env:SERVER_PORT='8098'
            $env:DATABASE_URL=$env:ERP_COMPANY_DATABASE_URL
            $env:DB_CONNECTION='postgres'
            $env:SESSION_COOKIE="${db}_session"
            $env:SESSION_DRIVER='database'
            $env:APP_DEBUG='false'
            $env:APP_ENV='local'
            try {
                $env:PGUSER=$db
                $env:PGPASSWORD=$password
                $env:PGDATABASE=$db
                Remove-Item Env:APP_KEY,Env:APP_PREVIOUS_KEYS -ErrorAction SilentlyContinue
                Copy-Item $Binary "$homeDir\browser-erp.exe"
                Copy-Item "$root\public\favicon.ico" "$homeDir\public\favicon.ico"
                switch ($Suite) {
                    'journey' { node "$PSScriptRoot\browser.mjs" }
                    'races' { node "$PSScriptRoot\races.mjs" }
                    'finance' { node "$PSScriptRoot\races.mjs" --finance }
                }
                if($LASTEXITCODE){throw 'Browser checks failed.'}
            } finally {
                $env:PGUSER=$login[0]
                $env:PGPASSWORD=[uri]::UnescapeDataString($login[1])
            }
        }
    } finally {
        Sql "DROP DATABASE $db"
        if(Test-Path $homeDir){Remove-Item -LiteralPath $homeDir -Recurse -Force}
    }
} finally { Sql "DROP ROLE $db" }

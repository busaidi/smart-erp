param(
    [Parameter(Mandatory)][ValidatePattern('^[a-z][a-z0-9_]{1,30}$')][string]$Code,
    [Parameter(Mandatory)][ValidateRange(1024,65535)][int]$Port,
    [string]$Binary="$PSScriptRoot\target\debug\smart-erp.exe",
    [string]$PgBin='C:\Program Files\PostgreSQL\18\bin',
    [switch]$Initialize
)
$ErrorActionPreference='Stop'
$base=Join-Path $env:LOCALAPPDATA "ERP-companies\$Code"
$database="erp_$Code"
$uri=[uri]$env:ERP_COMPANY_DATABASE_URL
if (!$uri -or $uri.Host -notin 'localhost','127.0.0.1' -or $uri.AbsolutePath -cne "/$database" -or $uri.Port -lt 1 -or $uri.Query -or $uri.Fragment) {
    throw "Set ERP_COMPANY_DATABASE_URL to a dedicated local PostgreSQL database named $database with an explicit port."
}
$login=$uri.UserInfo.Split(':',2)
if ($login[0] -cne $database -or $login.Count -ne 2) { throw "Use the dedicated login $database." }
$env:PGHOST=$uri.Host
$env:PGPORT=$uri.Port
$env:PGUSER=$database
$env:PGPASSWORD=[uri]::UnescapeDataString($login[1])
$env:PGDATABASE=$database
$ok=& "$PgBin\psql.exe" -X -w -At -c "SELECT NOT rolsuper AND NOT rolcreatedb AND NOT rolcreaterole AND NOT rolbypassrls AND current_user=current_database() FROM pg_roles WHERE rolname=current_user"
if ($LASTEXITCODE -or $ok -ne 't') { throw 'Expected a dedicated unprivileged database login.' }
$exe=(Resolve-Path $Binary).Path
$env:APP_BASE_PATH=$base
$env:APP_URL="http://127.0.0.1:$Port"
$env:SERVER_HOST='127.0.0.1'
$env:SERVER_PORT=$Port
$env:DATABASE_URL=$env:ERP_COMPANY_DATABASE_URL
$env:DB_CONNECTION='postgres'
$env:SESSION_COOKIE="${database}_session"
$env:SESSION_DRIVER='database'
$env:CACHE_STORE='database'
$env:QUEUE_CONNECTION='database'
$env:APP_DEBUG='false'
$env:APP_ENV='local'
Remove-Item Env:APP_KEY,Env:APP_PREVIOUS_KEYS -ErrorAction SilentlyContinue
if ($Initialize) {
    if (Test-Path $base) { throw 'This company directory already exists.' }
    $empty=& "$PgBin\psql.exe" -X -w -At -c "SELECT count(*) FROM information_schema.tables WHERE table_schema='public'"
    if ($LASTEXITCODE -or $empty -ne '0') { throw 'Initialization requires an empty database.' }
    foreach($folder in @('resources','public','storage\app','storage\logs')) {
        New-Item -ItemType Directory -Path "$base\$folder" -Force | Out-Null
    }
    (Get-Content "$PSScriptRoot\.env.example") -replace '^DATABASE_URL=.*','DATABASE_URL=postgres://invalid@127.0.0.1:1/unconfigured' | Set-Content "$base\.env.example" -Encoding Ascii
} elseif (!(Test-Path "$base\.env")) { throw 'Initialize this company first.' }
foreach($folder in @('public\build','resources\views','lang')) {
    Copy-Item "$PSScriptRoot\$folder" "$base\$(Split-Path $folder -Parent)" -Recurse -Force
}
Push-Location $base
try {
    if ($Initialize) {
        & $exe key:generate
        if ($LASTEXITCODE) { throw 'Key generation failed.' }
    }
    & $exe migrate
    if ($LASTEXITCODE) { throw 'Migration failed.' }
    if ($Initialize) {
        & $exe db:seed initial_admin
        if ($LASTEXITCODE) { throw 'Initial administrator setup failed.' }
    } else { & $exe }
} finally { Pop-Location }

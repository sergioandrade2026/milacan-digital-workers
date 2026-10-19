param([int]$Port=8080)
$ErrorActionPreference='Stop'
$workspace=Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $workspace
$env:NUMAMATSU_ORIGIN="http://localhost:$Port"
$env:NUMAMATSU_DATA_DIR=Join-Path $workspace 'data'
$env:NUMAMATSU_PORTFOLIO_DATA_DIR=Join-Path $workspace 'projects/portfolio/data'
$env:NUMAMATSU_DEMO_BILLING='1'
$env:NUMAMATSU_LOCAL_MAIL='1'
if (-not $env:NUMAMATSU_REQUIRE_EMAIL_VERIFICATION) {$env:NUMAMATSU_REQUIRE_EMAIL_VERIFICATION='0'}
& (Join-Path $workspace '.tools/dx.exe') serve --package numamatsu-platform --platform web --fullstack --port $Port --addr 127.0.0.1 --open false --interactive false

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
. .\env.ps1

$ErrorActionPreference = "Continue"
cargo build --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$ErrorActionPreference = "Stop"

New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\release\calendar-widget.exe dist\calendar-widget.exe -Force
Write-Host ("Built dist\calendar-widget.exe ({0:N1} MB)" -f ((Get-Item dist\calendar-widget.exe).Length / 1MB))

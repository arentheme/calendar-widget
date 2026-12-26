param([string]$LlvmMingw)

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
. .\env.ps1

if (-not $LlvmMingw) {
    $found = Get-ChildItem $env:LOCALAPPDATA -Directory -Filter "llvm-mingw-*-x86_64" -ErrorAction SilentlyContinue |
        Sort-Object Name -Descending | Select-Object -First 1
    if ($found) { $LlvmMingw = $found.FullName }
}
$bin = Join-Path $LlvmMingw "bin"
if (-not $LlvmMingw -or -not (Test-Path (Join-Path $bin "aarch64-w64-mingw32-clang.exe"))) {
    Write-Error "llvm-mingw not found. Unpack it into %LOCALAPPDATA% or pass -LlvmMingw <folder>."
}

$env:Path = "$env:Path;$bin"
$env:CARGO_TARGET_AARCH64_PC_WINDOWS_GNULLVM_LINKER = Join-Path $bin "aarch64-w64-mingw32-clang.exe"
$env:WINDRES = Join-Path $bin "aarch64-w64-mingw32-windres.exe"
$env:AR = Join-Path $bin "llvm-ar.exe"

$ErrorActionPreference = "Continue"
cargo build --release --target aarch64-pc-windows-gnullvm
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$ErrorActionPreference = "Stop"

New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\aarch64-pc-windows-gnullvm\release\calendar-widget.exe dist\calendar-widget-arm64.exe -Force
Write-Host ("Built dist\calendar-widget-arm64.exe ({0:N1} MB)" -f ((Get-Item dist\calendar-widget-arm64.exe).Length / 1MB))

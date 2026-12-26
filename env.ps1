$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if (Test-Path $cargoBin) { $env:Path = "$cargoBin;$env:Path" }

if (-not (Get-Command dlltool -ErrorAction SilentlyContinue)) {
    $packages = Join-Path $env:LOCALAPPDATA "Microsoft\WinGet\Packages"
    $dlltool = Get-ChildItem $packages -Directory -Filter "BrechtSanders.WinLibs*" -ErrorAction SilentlyContinue |
        ForEach-Object { Get-ChildItem $_.FullName -Recurse -Filter dlltool.exe -ErrorAction SilentlyContinue } |
        Select-Object -First 1
    if ($dlltool) { $env:Path = "$($dlltool.DirectoryName);$env:Path" }
}

$remap = @($env:USERPROFILE, $env:CARGO_HOME, $env:RUSTUP_HOME, $PSScriptRoot) | Where-Object { $_ } |
    ForEach-Object { "--remap-path-prefix=$_=." }
$env:CARGO_ENCODED_RUSTFLAGS = $remap -join [char]0x1f

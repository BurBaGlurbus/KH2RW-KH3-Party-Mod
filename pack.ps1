# Builds KH3 Party and packs it for players.
#
#   .\pack.ps1                        -> out\kh3-party.kh2mod
#   .\pack.ps1 -Install <mods folder> -> also copies it there as a folder mod
#
# Needs the rewrite's checkout beside this folder (..\KH2FinalRewrite), whose
# modding SDK it builds against, and the toolchain in rust-toolchain.toml.
param([string]$Install)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$crate = 'kh3-party'

$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
Push-Location $here
try {
    # cargo writes its progress to stderr, which is not an error here.
    $ErrorActionPreference = 'Continue'
    cargo build --release --target wasm32-unknown-unknown 2>&1 | ForEach-Object { "$_" }
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    $ErrorActionPreference = 'Stop'
} finally { Pop-Location }

$wasm = Join-Path $here 'target\wasm32-unknown-unknown\release\kh3_party.wasm'
$out = Join-Path $here "out\$crate"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item (Join-Path $here 'mod.json') $out
Copy-Item $wasm (Join-Path $out 'mod.wasm')
$logo = Join-Path $here 'logo.png'
if (Test-Path $logo) { Copy-Item $logo $out }

# The .kh2mod: a ZIP with forward-slash names (what the game reads).
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$package = Join-Path $here "out\$crate.kh2mod"
if (Test-Path $package) { Remove-Item -Force $package }
$zip = [System.IO.Compression.ZipFile]::Open($package, 'Create')
try {
    $root = (Resolve-Path $out).Path.TrimEnd('\') + '\'
    Get-ChildItem -Recurse -File $out | ForEach-Object {
        $name = $_.FullName.Substring($root.Length) -replace '\\', '/'
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $_.FullName, $name, 'Optimal') | Out-Null
    }
} finally { $zip.Dispose() }
Write-Host "Packed $package"

if ($Install) {
    $target = Join-Path $Install $crate
    if (Test-Path $target) { Remove-Item -Recurse -Force $target }
    Copy-Item -Recurse $out $target
    Write-Host "Installed as a folder mod: $target"
}

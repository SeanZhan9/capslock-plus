# Package the two Windows x64 binaries from cargo build --release --bins.
param([string] $Makensis = 'makensis.exe')

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$payload = Join-Path $root 'target/release'
$dist = Join-Path $root 'target/dist'
$setup = Join-Path $dist 'CapsLock-Plus-Setup-x64.exe'
$portable = Join-Path $dist 'CapsLock-Plus-portable-x64.zip'

if ($Makensis -eq 'makensis.exe' -and !(Get-Command $Makensis -ErrorAction SilentlyContinue)) {
    $Makensis = Join-Path ${env:ProgramFiles(x86)} 'NSIS/Bin/makensis.exe'
}

# Use an explicit list so local configuration and debug symbols cannot enter the ZIP.
$background = Get-Item -LiteralPath (Join-Path $payload 'capslock-plus.exe')
$settings = Get-Item -LiteralPath (Join-Path $payload 'capslock-plus-settings.exe')
$version = $background.VersionInfo.ProductVersion
if (!$version -or $settings.VersionInfo.ProductVersion -cne $version) {
    throw 'Rebuild both executables with the same product version before packaging.'
}
if ($env:CAPSLOCK_PLUS_VERSION -and $env:CAPSLOCK_PLUS_VERSION -cne $version) {
    throw "Expected version $env:CAPSLOCK_PLUS_VERSION, found $version."
}

New-Item -ItemType Directory -Path $dist -Force | Out-Null
& $Makensis /V2 /WX "/DPAYLOAD_DIR=$payload" "/DOUTPUT_FILE=$setup" "/DPRODUCT_VERSION=$version" (Join-Path $PSScriptRoot 'windows.nsi')
if ($LASTEXITCODE -ne 0 -or (Get-Item -LiteralPath $setup).VersionInfo.ProductVersion -cne $version) {
    throw "Failed to build the installer for $version."
}
$iconsLicense = Join-Path $root 'assets/LUCIDE-LICENSE.txt'
Compress-Archive -LiteralPath $background.FullName, $settings.FullName, $iconsLicense -DestinationPath $portable -Force

$checksums = foreach ($file in $setup, $portable) {
    $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $(Split-Path -Leaf $file)"
}
# Use LF even on Windows so sha256sum can verify the files on the publishing runner.
[IO.File]::WriteAllText((Join-Path $dist 'SHA256SUMS.txt'), ($checksums -join "`n") + "`n")
Write-Host "Packaged CapsLock Plus $version in $dist"

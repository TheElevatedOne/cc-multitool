# Packs the built program into dist\cc-multitool-<version>-windows-x86_64.zip, with README, CHANGELOG and LICENSE.
#   packaging\make-release-zip.ps1 <version>
param([Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$name = "cc-multitool-$Version-windows-x86_64"
$stage = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory "$stage\$name", "$root\dist" -Force | Out-Null
try {
    Copy-Item "$root\target\release\cc-multitool.exe", "$root\README.md", "$root\CHANGELOG.md", "$root\LICENSE" "$stage\$name"
    Compress-Archive "$stage\$name" "$root\dist\$name.zip" -Force
    $sum = (Get-FileHash "$root\dist\$name.zip" -Algorithm SHA256).Hash.ToLower()
    [IO.File]::WriteAllText("$root\dist\$name.zip.sha256", "$sum  $name.zip`n")
}
finally {
    Remove-Item -Recurse -Force $stage
}
Write-Output "$root\dist\$name.zip"

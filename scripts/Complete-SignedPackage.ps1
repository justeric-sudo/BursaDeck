[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$ExpectedThumbprint
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Split-Path -Parent $PSScriptRoot)
if ($ExpectedThumbprint -notmatch '^[0-9a-fA-F]{40}$') { throw 'Invalid signing certificate thumbprint.' }
$signature = Get-AuthenticodeSignature -LiteralPath $Executable
if ($signature.Status -ne 'Valid' -or !$signature.TimeStamperCertificate -or
    $signature.SignerCertificate.Thumbprint -ne $ExpectedThumbprint) {
    throw 'Rejected signature, publisher or timestamp.'
}
$version = (cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).packages[0].version
$info = (Get-Item -LiteralPath $Executable).VersionInfo
if ($info.ProductName -cne 'ReelWatch' -or $info.ProductVersion -cne $version -or
    $info.FileVersion -cne $version -or $info.OriginalFilename -cne 'ReelWatch.exe') {
    throw 'Signed executable metadata mismatch.'
}
$stage = New-Item -ItemType Directory -Path "target/signed-stage-$([guid]::NewGuid())"
Copy-Item -LiteralPath $Executable -Destination "$stage/ReelWatch.exe"
Copy-Item README.md,LICENSE,NOTICES.txt -Destination $stage
$name = "ReelWatch-$version-Windows-x64-Portable.zip"
Compress-Archive -Path "$stage/*" -DestinationPath "target/dist/$name" -Force
$hash = (Get-FileHash "target/dist/$name" -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $name" | Set-Content -Encoding ascii target/dist/SHA256SUMS.txt
Write-Host "Verified signed package $name"

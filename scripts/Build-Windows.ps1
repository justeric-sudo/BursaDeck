# Run from PowerShell 7 with the Rust MSVC toolchain and Windows SDK installed.
[CmdletBinding()]
param([string]$CertificateThumbprint, [uri]$TimestampUrl)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Split-Path -Parent $PSScriptRoot)
$env:CARGO_TARGET_DIR = Join-Path $PWD 'target'
$target = 'x86_64-pc-windows-msvc'
if (-not (Get-Command rc.exe -ErrorAction SilentlyContinue)) {
    $sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\rc.exe" |
        Sort-Object FullName -Descending | Select-Object -First 1
    if (!$sdk) { throw 'Install the Windows SDK resource compiler.' }
    $env:PATH = "$($sdk.DirectoryName);$env:PATH"
}
$project = cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json
$version = $project.packages[0].version
if ($version -notmatch '^\d+\.\d+\.\d+(-beta\.[1-9]\d*)?$') { throw 'Expected a stable or numbered beta version.' }
cargo test --locked --target $target
if ($LASTEXITCODE) { throw 'Rust tests failed.' }
cargo build --locked --release --target $target
if ($LASTEXITCODE) { throw 'Windows build failed.' }
$stage = New-Item -ItemType Directory -Path "target/stage-$([guid]::NewGuid())"
Copy-Item "target/$target/release/bursadeck.exe" "$stage/BursaDeck.exe"
Copy-Item README.md,LICENSE,NOTICES.txt -Destination $stage
$exe = "$stage/BursaDeck.exe"
$info = (Get-Item $exe).VersionInfo
if ($info.ProductName -cne 'BursaDeck' -or $info.ProductVersion -cne $version -or $info.FileVersion -cne $version -or $info.OriginalFilename -cne 'BursaDeck.exe') {
    throw "Unexpected executable metadata $($info.ProductName) $($info.ProductVersion)"
}
Write-Host "Verified Windows metadata for $($info.ProductName) $version"
$label = 'Unsigned'
if ($CertificateThumbprint) {
    if (!$TimestampUrl -or !$TimestampUrl.IsAbsoluteUri) { throw 'Supply a timestamp server URI.' }
    $cert = Get-Item "Cert:/CurrentUser/My/$CertificateThumbprint"
    if (!$cert.HasPrivateKey) { throw 'Signing key unavailable.' }
    $signature = Set-AuthenticodeSignature -FilePath $exe -Certificate $cert -HashAlgorithm SHA256 -TimestampServer $TimestampUrl.AbsoluteUri
    $check = Get-AuthenticodeSignature $exe
    if ($signature.Status -ne 'Valid' -or $check.Status -ne 'Valid' -or !$check.TimeStamperCertificate -or $check.SignerCertificate.Thumbprint -ne $cert.Thumbprint) {
        throw 'Signature or timestamp verification failed.'
    }
    $label = 'Signed'
}
$out = New-Item -Force -ItemType Directory -Path 'target/dist'
$name = "BursaDeck-$version-Windows-x64-Portable.zip"
Compress-Archive -Path "$stage/*" -DestinationPath "$out/$name" -Force
$hash = (Get-FileHash "$out/$name" -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $name" | Set-Content -Encoding ascii "$out/SHA256SUMS.txt"
Write-Host "$label package $out/$name"

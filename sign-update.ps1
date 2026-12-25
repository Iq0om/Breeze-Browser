$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$v=(cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json).packages[0].version
$file="$pwd\dist\Breeze-Setup-$v-x64.exe"
$key=[Security.Cryptography.CngKey]::Open('Breeze-Release-v1')
$signer=[Security.Cryptography.ECDsaCng]::new($key)
try {
    $hash=[Security.Cryptography.SHA256]::Create().ComputeHash([IO.File]::ReadAllBytes($file))
    $msg=[Text.Encoding]::ASCII.GetBytes("Breeze/windows-x64/$v/$([Convert]::ToBase64String($hash))")
    $sig=$signer.SignData($msg,[Security.Cryptography.HashAlgorithmName]::SHA256)
    [IO.File]::WriteAllBytes("$file.sig",$sig)
} finally {$signer.Dispose();$key.Dispose()}
cargo test --release --locked upgrade::tests::signed_package -- --ignored
if($LASTEXITCODE){throw 'Signature verification failed'}
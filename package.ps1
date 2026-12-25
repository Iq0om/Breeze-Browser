$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
if(!$env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR="$PSScriptRoot\target"}
if(!$env:RUSTFLAGS){$env:RUSTFLAGS="--remap-path-prefix=$env:USERPROFILE=/build -C strip=symbols"}
foreach($test in 'youtube-test.cjs','idle-check.cjs','panel-check.cjs','about-check.cjs'){
 node $test
 if($LASTEXITCODE){throw "Test failed $test"}
}
cargo test --release --locked
if($LASTEXITCODE){throw 'Rust tests failed'}
cargo build --release --locked
if($LASTEXITCODE){throw 'Release build failed'}
$all=(cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-gnu | ConvertFrom-Json).packages
$binding=$all|Where-Object name -eq webview2-com-sys
$loader=Join-Path (Split-Path $binding.manifest_path) 'x64\WebView2Loader.dll'
if((Get-FileHash $loader).Hash -ne '8427B1FC58EC707813E5C0A51EB5D69397BB333250A7B891BE4D3B123F1E0F1C'){throw 'Unexpected loader'}
New-Item dist\portable -ItemType Directory -Force|Out-Null
Copy-Item "$env:CARGO_TARGET_DIR\release\launcher.exe" dist\BreezeLauncher.exe -Force
Copy-Item "$env:CARGO_TARGET_DIR\release\breeze.exe" 'dist\portable\Breeze.exe' -Force
Copy-Item $loader,README.md,THIRD-PARTY.txt dist\portable -Force
$zip='dist\Breeze-Portable-0.9.10-x64.zip'
$setup='dist\Breeze-Setup-0.9.10-x64.exe'
Compress-Archive -Path dist\portable\Breeze.exe,dist\portable\WebView2Loader.dll,dist\portable\README.md,dist\portable\THIRD-PARTY.txt -DestinationPath $zip -Force
makensis -V2 setup.nsi
if($LASTEXITCODE -or !(Test-Path $setup)){throw 'Installer build failed'}
Get-FileHash $setup,$zip|ForEach-Object {"$($_.Hash)  $(Split-Path $_.Path -Leaf)"}|Set-Content dist\SHA256SUMS.txt -Encoding ascii
Get-Content dist\SHA256SUMS.txt

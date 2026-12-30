$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot
python prepare.py
if ($LASTEXITCODE -ne 0) {throw 'Could not prepare extension packages'}
python desktop/icons/build.py
if ($LASTEXITCODE -ne 0) {throw 'Could not prepare toolbar icons'}
python filter/build.py
if ($LASTEXITCODE -ne 0) {throw 'Could not build the YouTube filter'}
python localize.py
if ($LASTEXITCODE -ne 0) {throw 'Localization failed'}
function Build-ReleaseTarget([string]$Package) {
    $log = Join-Path $env:TEMP "$Package-build.log"
    & cargo build --locked --release -j 3 -p $Package *> $log
    $code=$LASTEXITCODE
    if ($code -ne 0) {
        Get-Content -LiteralPath $log | Select-Object -Last 40 | ForEach-Object {$_.Substring(0,[Math]::Min(250,$_.Length))}
        throw "$Package (exit $code)"
    }
}
Build-ReleaseTarget 'youtube-desktop'
# The Tauri installer embeds the exact application bytes produced above.
Build-ReleaseTarget 'youtube-setup'
New-Item -ItemType Directory -Force -Path 'Release/Portable' | Out-Null
Copy-Item -LiteralPath 'target/release/YouTube.exe','target/release/WebView2Loader.dll' -Destination 'Release/Portable' -Force
Copy-Item -LiteralPath 'target/release/YouTubeSetup.exe','target/release/WebView2Loader.dll' -Destination 'Release' -Force
$validation=Join-Path $PSScriptRoot ('target/Проверка сборки '+[guid]::NewGuid().ToString('N'))
$installer=Start-Process -FilePath "$PSScriptRoot/Release/YouTubeSetup.exe" -WindowStyle Hidden -ArgumentList ('--verify "'+$validation+'"') -PassThru -Wait
if ($installer.ExitCode -ne 0) {throw 'Installer verification failed'}
foreach ($file in 'YouTube.exe','WebView2Loader.dll','YouTubeSetup.exe') {
    $hash=(Get-FileHash -LiteralPath (Join-Path $validation $file)).Hash
    if ($hash -ne (Get-FileHash -LiteralPath "target/release/$file").Hash) {throw "Mismatch: $file"}
}
$paths=@('Portable/YouTube.exe','Portable/WebView2Loader.dll','YouTubeSetup.exe','WebView2Loader.dll')
$paths | ForEach-Object { (Get-FileHash -LiteralPath "Release/$_").Hash+'  '+$_ } | Set-Content -LiteralPath 'Release/SHA256.txt' -Encoding ascii
Get-Content -LiteralPath 'Release/SHA256.txt'


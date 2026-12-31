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
foreach ($binary in 'YouTube.exe','YouTubeSetup.exe') {
    $imports = & objdump -p "target/release/$binary" | Select-String 'DLL Name: WebView2Loader\.dll'
    if ($LASTEXITCODE -ne 0 -or $imports) {throw "Standalone EXE check failed for $binary"}
}
New-Item -ItemType Directory -Force -Path 'Release/Portable' | Out-Null
Copy-Item -LiteralPath 'target/release/YouTube.exe' -Destination 'Release/Portable' -Force
Copy-Item -LiteralPath 'target/release/YouTubeSetup.exe' -Destination 'Release' -Force
$validation=Join-Path $PSScriptRoot ('target/Проверка сборки '+[guid]::NewGuid().ToString('N'))
$installer=Start-Process -FilePath "$PSScriptRoot/Release/YouTubeSetup.exe" -WindowStyle Hidden -ArgumentList ('--verify "'+$validation+'"') -PassThru -Wait
if ($installer.ExitCode -ne 0) {throw 'Installer verification failed'}
foreach ($file in 'YouTube.exe','YouTubeSetup.exe') {
    $hash=(Get-FileHash -LiteralPath (Join-Path $validation $file)).Hash
    if ($hash -ne (Get-FileHash -LiteralPath "target/release/$file").Hash) {throw "Mismatch: $file"}
}
$paths=@('Portable/YouTube.exe','YouTubeSetup.exe')
$paths | ForEach-Object { (Get-FileHash -LiteralPath "Release/$_").Hash+'  '+$_ } | Set-Content -LiteralPath 'Release/SHA256.txt' -Encoding ascii
Get-Content -LiteralPath 'Release/SHA256.txt'


$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$dir=$env:YT_HOME
$exe=Join-Path $dir 'YouTube.exe'
$key='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Local.YouTube.Desktop'
$old=(Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue).InstallLocation
if ($old -and $old -ne $dir -and (Test-Path -LiteralPath (Join-Path $old '.installed'))) {
    throw 'YouTube is installed in another folder. Select the existing installation.'
}
$shell=New-Object -ComObject WScript.Shell
$links=@([Environment]::GetFolderPath('Programs'))
if ($env:YT_DESKTOP -eq '1') {$links+=[Environment]::GetFolderPath('DesktopDirectory')}
foreach ($folder in $links) {
    $file=Join-Path $folder 'YouTube Desktop.lnk'
    $link=$shell.CreateShortcut($file)
    if ((Test-Path -LiteralPath $file) -and $link.TargetPath -ne $exe) {throw "Shortcut already exists in $folder"}
}
foreach ($folder in $links) {
    $link=$shell.CreateShortcut((Join-Path $folder 'YouTube Desktop.lnk'))
    $link.TargetPath=$exe
    $link.WorkingDirectory=$dir
    $link.IconLocation=$exe+',0'
    $link.Save()
}
New-Item -Path $key -Force | Out-Null
Set-ItemProperty -LiteralPath $key -Name DisplayName -Value 'YouTube Desktop'
Set-ItemProperty -LiteralPath $key -Name InstallLocation -Value $dir
Set-ItemProperty -LiteralPath $key -Name DisplayIcon -Value $exe
Set-ItemProperty -LiteralPath $key -Name DisplayVersion -Value '1.0.0'
Set-ItemProperty -LiteralPath $key -Name UninstallString -Value ('"'+(Join-Path $dir 'YouTubeSetup.exe')+'" --uninstall')


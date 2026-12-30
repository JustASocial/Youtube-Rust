$ErrorActionPreference='Stop'
$dir=$env:YT_HOME
$key='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Local.YouTube.Desktop'
if ((Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue).InstallLocation -eq $dir) {
    Remove-Item -LiteralPath $key
}
$shell=New-Object -ComObject WScript.Shell
foreach ($folder in 'Programs','DesktopDirectory') {
    $file=Join-Path ([Environment]::GetFolderPath($folder)) 'YouTube Desktop.lnk'
    if ((Test-Path -LiteralPath $file) -and $shell.CreateShortcut($file).TargetPath -eq (Join-Path $dir 'YouTube.exe')) {
        Remove-Item -LiteralPath $file
    }
}


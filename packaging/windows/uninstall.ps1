# Removes PaperView. Your library, settings and reading positions stay in
# %APPDATA%\PaperView (covers and cloud downloads in %LOCALAPPDATA%\PaperView);
# delete those folders too to forget everything.
$ErrorActionPreference = 'Stop'
$dest = Join-Path $env:LOCALAPPDATA 'Programs\PaperView'
$exe = Join-Path $dest 'paperview.exe'

$running = Get-Process paperview -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -and ($_.Path -ieq $exe) }
if ($running) {
    Write-Host 'PaperView is open. Close its windows, then run this again.'
    exit 1
}

if (Test-Path $exe) {
    Start-Process -FilePath $exe -ArgumentList '--unregister' -Wait
}
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'PaperView.lnk'
Remove-Item $link -Force -ErrorAction SilentlyContinue
# Run from a copy elsewhere: this script lives in the folder it removes.
Remove-Item $dest -Recurse -Force -ErrorAction SilentlyContinue
Write-Host 'PaperView is uninstalled.'

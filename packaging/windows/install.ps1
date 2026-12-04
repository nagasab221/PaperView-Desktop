# Installs PaperView for you alone (no admin rights needed):
#   %LOCALAPPDATA%\Programs\PaperView\   the program and its PDF engine (PDFium)
# and adds it to the Start menu and to "Open with" for PDFs and ebooks.
# Run it again from a newer download to update.
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$dest = Join-Path $env:LOCALAPPDATA 'Programs\PaperView'
$exe = Join-Path $dest 'paperview.exe'

$running = Get-Process paperview -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -and ($_.Path -ieq $exe) }
if ($running) {
    Write-Host 'PaperView is open. Close its windows, then run this again.'
    exit 1
}

New-Item -ItemType Directory -Force $dest | Out-Null
foreach ($f in 'paperview.exe', 'pdfium.dll', 'uninstall.ps1', 'uninstall.cmd', 'README.txt') {
    Copy-Item (Join-Path $here $f) $dest -Force
}
Copy-Item (Join-Path $here 'licenses') $dest -Recurse -Force

$programs = [Environment]::GetFolderPath('Programs')
$link = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $programs 'PaperView.lnk'))
$link.TargetPath = $exe
$link.WorkingDirectory = $dest
$link.IconLocation = "$exe,0"
$link.Description = 'A calm, fast reader for PDFs and ebooks'
$link.Save()

Start-Process -FilePath $exe -ArgumentList '--register' -Wait
Write-Host 'PaperView is installed. Open it from the Start menu.'

# Cài china-sub cho người dùng hiện tại (không cần quyền admin):
#   irm https://raw.githubusercontent.com/nguucode/cnvid-sub/main/install.ps1 | iex
# Cài từ bản build tại máy:  .\install.ps1 -Exe target\release\china-sub.exe
param([string]$Exe)
$ErrorActionPreference = 'Stop'

$dir = Join-Path $env:LOCALAPPDATA 'Programs\china-sub'
New-Item -ItemType Directory -Force $dir | Out-Null
$dest = Join-Path $dir 'china-sub.exe'
if ($Exe) {
    Copy-Item $Exe $dest -Force
} else {
    Write-Host 'Dang tai china-sub.exe...'
    Invoke-WebRequest 'https://github.com/nguucode/cnvid-sub/releases/latest/download/china-sub.exe' -OutFile $dest
}

$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if (($userPath -split ';') -notcontains $dir) {
    [Environment]::SetEnvironmentVariable('Path', "$userPath;$dir".TrimStart(';'), 'User')
    Write-Host "Da them $dir vao PATH (mo cua so PowerShell moi de dung lenh china-sub)."
}

# Loi tat trong Start Menu de mo giao dien cua so.
$lnk = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'china-sub.lnk'))
$lnk.TargetPath = $dest
$lnk.Save()

if (-not (Get-Command ffmpeg -ErrorAction SilentlyContinue)) {
    Write-Host 'Chua co ffmpeg, dang cai bang winget...'
    winget install --id Gyan.FFmpeg -e --scope user
}

# Rust/whisper.cpp/ONNX Runtime can Visual C++ runtime; may moi cai Windows co the chua co.
if (-not (Test-Path "$env:SystemRoot\System32\vcruntime140_1.dll")) {
    Write-Host 'Chua co Visual C++ runtime, dang cai bang winget...'
    winget install --id Microsoft.VCRedist.2015+.x64 -e
}

# ffmpeg vua cai chua co trong PATH cua cua so nay: nap lai PATH roi tai san model.
$env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User') + ";$env:LOCALAPPDATA\Microsoft\WinGet\Links"
& $dest --setup

Write-Host ''
Write-Host "Da cai: $dest"
Write-Host 'Dung:  mo "china-sub" trong Start Menu, hoac go lenh: china-sub "D:\video\abc.mp4"'

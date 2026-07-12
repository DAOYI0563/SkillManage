# Install SkillManage portable build into the current user profile
# (no admin rights). Creates Start Menu / optional Desktop shortcuts.
#
# Usage (from repo root, after build-windows.ps1):
#   .\scripts\install-portable.ps1
#   .\scripts\install-portable.ps1 -Source "D:\path\to\SkillManage"
#   .\scripts\install-portable.ps1 -DesktopShortcut

param(
    [string]$Source = "",
    [switch]$DesktopShortcut
)

$ErrorActionPreference = "Stop"
$Root = Resolve-Path (Join-Path $PSScriptRoot "..")

if (-not $Source) {
    $Source = Join-Path $Root "dist\SkillManage"
}
$Source = Resolve-Path $Source
$exe = Join-Path $Source "SkillManage.exe"
if (-not (Test-Path $exe)) {
    throw "SkillManage.exe not found under $Source. Run scripts\build-windows.ps1 first."
}

$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\SkillManage"
Write-Host "Install source : $Source"
Write-Host "Install target : $InstallDir"

if (Test-Path $InstallDir) {
    Write-Host "Removing previous install..."
    # Stop running instance if any
    Get-Process -Name "SkillManage" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 400
    Remove-Item -Recurse -Force $InstallDir
}

New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
Copy-Item -Path (Join-Path $Source "*") -Destination $InstallDir -Recurse -Force

$InstalledExe = Join-Path $InstallDir "SkillManage.exe"

# Start Menu shortcut
$startMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\SkillManage"
New-Item -ItemType Directory -Path $startMenu -Force | Out-Null
$Wsh = New-Object -ComObject WScript.Shell
$lnk = $Wsh.CreateShortcut((Join-Path $startMenu "SkillManage.lnk"))
$lnk.TargetPath = $InstalledExe
$lnk.WorkingDirectory = $InstallDir
$lnk.IconLocation = "$InstalledExe,0"
$lnk.Description = "SkillManage - Local Agent Skill Manager"
$lnk.Save()

if ($DesktopShortcut) {
    $desk = [Environment]::GetFolderPath("Desktop")
    $dlnk = $Wsh.CreateShortcut((Join-Path $desk "SkillManage.lnk"))
    $dlnk.TargetPath = $InstalledExe
    $dlnk.WorkingDirectory = $InstallDir
    $dlnk.IconLocation = "$InstalledExe,0"
    $dlnk.Description = "SkillManage - Local Agent Skill Manager"
    $dlnk.Save()
}

# Uninstall helper
$uninstall = @"
@echo off
echo Uninstalling SkillManage...
taskkill /IM SkillManage.exe /F >nul 2>nul
rmdir /s /q "%LOCALAPPDATA%\Programs\SkillManage"
rmdir /s /q "%APPDATA%\Microsoft\Windows\Start Menu\Programs\SkillManage"
del /q "%USERPROFILE%\Desktop\SkillManage.lnk" 2>nul
echo Done. User data remains at %LOCALAPPDATA%\SkillManage
pause
"@
Set-Content -Path (Join-Path $InstallDir "Uninstall.bat") -Value $uninstall -Encoding ASCII

Write-Host ""
Write-Host "Installed successfully." -ForegroundColor Green
Write-Host "  App     : $InstalledExe"
Write-Host "  Start   : Start Menu -> SkillManage"
Write-Host "  Data    : $env:LOCALAPPDATA\SkillManage"
Write-Host "  Remove  : $InstallDir\Uninstall.bat"
Write-Host ""
Write-Host "Launching..."
Start-Process -FilePath $InstalledExe

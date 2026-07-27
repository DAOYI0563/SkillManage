@echo off
setlocal
cd /d "%~dp0"
for /f "usebackq delims=" %%i in (`powershell.exe -NoProfile -Command "(Get-Content -Raw 'src-tauri\tauri.conf.json' | ConvertFrom-Json).version"`) do set "APP_VERSION=%%i"
if defined APP_VERSION if exist "artifacts\SkillManage-%APP_VERSION%\SkillManage.exe" (
  start "" "artifacts\SkillManage-%APP_VERSION%\SkillManage.exe"
  exit /b 0
)
echo Release executable not found. Building SkillManage first...
call scripts\build-tauri-windows.cmd || exit /b 1
start "" "src-tauri\target\release\SkillManage.exe"

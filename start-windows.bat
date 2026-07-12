@echo off
setlocal
cd /d "%~dp0"
if exist "artifacts\SkillManage-0.2.1\SkillManage.exe" (
  start "" "artifacts\SkillManage-0.2.1\SkillManage.exe"
  exit /b 0
)
echo Release executable not found. Building SkillManage first...
call scripts\build-tauri-windows.cmd || exit /b 1
start "" "src-tauri\target\release\SkillManage.exe"

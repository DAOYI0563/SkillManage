@echo off
setlocal
for /f "usebackq delims=" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSINSTALL=%%i"
if not defined VSINSTALL echo Visual Studio C++ Build Tools not found. & exit /b 1
call "%VSINSTALL%\VC\Auxiliary\Build\vcvars64.bat" >nul
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
set "SKILLMANAGE_REAL_LLM_ROOT=%~dp0..\fixtures\compat\skills"
set "SKILLMANAGE_REAL_LLM_ENV=%~dp0..\.env"
cd /d "%~dp0.."
cargo test --manifest-path src-tauri\Cargo.toml analyzes_real_fixture_when_explicitly_enabled -- --nocapture

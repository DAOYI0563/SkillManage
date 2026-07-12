@echo off
setlocal
for /f "usebackq delims=" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSINSTALL=%%i"
if not defined VSINSTALL echo Visual Studio C++ Build Tools not found. & exit /b 1
call "%VSINSTALL%\VC\Auxiliary\Build\vcvars64.bat" >nul
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
for /f "usebackq delims=" %%i in (`wsl.exe -d Ubuntu -e sh -lc "printf '%%s' \"$HOME\""`) do set "WSL_HOME=%%i"
set "WSL_HOME=%WSL_HOME:/=\%"
if exist "\\wsl.localhost\Ubuntu%WSL_HOME%\.skillmanage-test" set "SKILLMANAGE_WSL_FIXTURE_ROOT=\\wsl.localhost\Ubuntu%WSL_HOME%\.skillmanage-test"
if exist "%~dp0..\data\skillmanage.db" set "SKILLMANAGE_LEGACY_DB=%~dp0..\data\skillmanage.db"
cd /d "%~dp0.."
cargo fmt --manifest-path src-tauri\Cargo.toml --check || exit /b 1
cargo check --manifest-path src-tauri\Cargo.toml || exit /b 1
cargo clippy --manifest-path src-tauri\Cargo.toml --all-targets -- -D warnings || exit /b 1
cargo test --manifest-path src-tauri\Cargo.toml || exit /b 1

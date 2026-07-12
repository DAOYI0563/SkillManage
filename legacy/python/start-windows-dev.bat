@echo off
setlocal EnableExtensions
cd /d "%~dp0"

where uv >nul 2>nul
if errorlevel 1 (
  echo [ERROR] 未找到 uv。请先安装: https://docs.astral.sh/uv/
  exit /b 1
)
where npm >nul 2>nul
if errorlevel 1 (
  echo [ERROR] 未找到 npm。请安装 Node.js
  exit /b 1
)

if not exist "backend\.venv" (
  pushd backend
  uv sync
  if errorlevel 1 exit /b 1
  popd
)

pushd frontend
if not exist "node_modules" (
  call npm install
  if errorlevel 1 exit /b 1
)
popd

if not exist ".env" if exist ".env.example" copy /Y ".env.example" ".env" >nul
if not exist "data" mkdir data

set "DATA_DIR=%CD%\data"
set "FORCE_HOST_HOME_MOUNT=0"
if not defined HOST_HOME set "HOST_HOME=%USERPROFILE%"
set "HOST_HOME_MOUNT=%HOST_HOME%"
set "LLM_ENV_PATH=%CD%\.env"

echo 启动开发模式：
echo   后端 http://127.0.0.1:8000
echo   前端 http://127.0.0.1:5173  (代理 /api -^> 8000)
echo.

start "SkillManage-backend" cmd /k "cd /d "%CD%\backend" && set DATA_DIR=%DATA_DIR%&& set FORCE_HOST_HOME_MOUNT=0&& set HOST_HOME=%HOST_HOME%&& set HOST_HOME_MOUNT=%HOST_HOME_MOUNT%&& set LLM_ENV_PATH=%LLM_ENV_PATH%&& uv run uvicorn app.main:app --reload --host 0.0.0.0 --port 8000"
start "SkillManage-frontend" cmd /k "cd /d "%CD%\frontend" && set VITE_PROXY_TARGET=http://127.0.0.1:8000&& npm run dev"

echo 已打开两个终端窗口。关闭对应窗口即可停止服务。
endlocal

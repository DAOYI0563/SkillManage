@echo off
setlocal EnableExtensions
cd /d "%~dp0"

where uv >nul 2>nul
if errorlevel 1 (
  echo [ERROR] 未找到 uv。请先安装: https://docs.astral.sh/uv/
  exit /b 1
)

if not exist "backend\.venv" (
  echo [1/3] 安装后端依赖...
  pushd backend
  uv sync
  if errorlevel 1 exit /b 1
  popd
) else (
  echo [1/3] 后端依赖已存在，跳过 uv sync
)

if not exist "frontend\dist\index.html" (
  echo [2/3] 构建前端...
  where npm >nul 2>nul
  if errorlevel 1 (
    echo [ERROR] 未找到 npm，无法构建前端。请安装 Node.js 后重试，或手动执行: cd frontend ^&^& npm install ^&^& npm run build
    exit /b 1
  )
  pushd frontend
  if not exist "node_modules" (
    call npm install
    if errorlevel 1 exit /b 1
  )
  call npm run build
  if errorlevel 1 exit /b 1
  popd
) else (
  echo [2/3] 前端 dist 已存在，跳过 build
)

if not exist ".env" (
  if exist ".env.example" (
    copy /Y ".env.example" ".env" >nul
    echo 已从 .env.example 创建 .env，请按需填写 LLM 配置
  )
)

if not exist "data" mkdir data

set "DATA_DIR=%CD%\data"
set "FORCE_HOST_HOME_MOUNT=0"
if not defined HOST_HOME set "HOST_HOME=%USERPROFILE%"
set "HOST_HOME_MOUNT=%HOST_HOME%"
set "LLM_ENV_PATH=%CD%\.env"
set "FRONTEND_DIST=%CD%\frontend\dist"

echo [3/3] 启动 SkillManage: http://127.0.0.1:8000
echo 数据目录: %DATA_DIR%
echo 默认 skills 基目录: %HOST_HOME%
echo.

pushd backend
uv run uvicorn app.main:app --host 0.0.0.0 --port 8000
popd
endlocal

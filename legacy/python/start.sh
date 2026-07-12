#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"

if ! command -v uv >/dev/null 2>&1; then
  echo "[ERROR] 未找到 uv。请先安装: https://docs.astral.sh/uv/"
  exit 1
fi

if [[ ! -d backend/.venv ]]; then
  echo "[1/3] 安装后端依赖..."
  (cd backend && uv sync)
else
  echo "[1/3] 后端依赖已存在，跳过 uv sync"
fi

if [[ ! -f frontend/dist/index.html ]]; then
  echo "[2/3] 构建前端..."
  if ! command -v npm >/dev/null 2>&1; then
    echo "[ERROR] 未找到 npm，无法构建前端"
    exit 1
  fi
  (cd frontend && { [[ -d node_modules ]] || npm install; } && npm run build)
else
  echo "[2/3] 前端 dist 已存在，跳过 build"
fi

if [[ ! -f .env && -f .env.example ]]; then
  cp .env.example .env
  echo "已从 .env.example 创建 .env，请按需填写 LLM 配置"
fi
mkdir -p data

export DATA_DIR="${DATA_DIR:-$ROOT/data}"
export FORCE_HOST_HOME_MOUNT="${FORCE_HOST_HOME_MOUNT:-0}"
export HOST_HOME="${HOST_HOME:-$HOME}"
export HOST_HOME_MOUNT="${HOST_HOME_MOUNT:-$HOST_HOME}"
export LLM_ENV_PATH="${LLM_ENV_PATH:-$ROOT/.env}"
export FRONTEND_DIST="${FRONTEND_DIST:-$ROOT/frontend/dist}"

echo "[3/3] 启动 SkillManage: http://127.0.0.1:8000"
echo "数据目录: $DATA_DIR"
echo "默认 skills 基目录: $HOST_HOME"
echo
cd backend
exec uv run uvicorn app.main:app --host 0.0.0.0 --port 8000

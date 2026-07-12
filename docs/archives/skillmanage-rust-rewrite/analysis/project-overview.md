# SkillManage Rust/Tauri 重写：项目概览

## 1. 重写方向

- 目标平台：仅支持 Windows 桌面。
- 核心目标：显著降低安装体积、常驻内存和启动开销，同时保留现有 Skill 管理、SQLite 数据、LLM 分析与 Windows 路径兼容能力。
- 推荐目标栈：Tauri 2 + React/TypeScript + Rust，不再内置 Python、FastAPI、Uvicorn、PySide6、QtWebEngine 或本地 HTTP 服务。

## 2. 当前架构

```text
当前存在两套 UI：

React/Vite UI -> FastAPI -> Python services/scanner/llm -> SQLite/文件系统/LLM

PySide6 原生 UI -> Python services/scanner/llm -> SQLite/文件系统/LLM
```

桌面发行版实际入口是 `desktop/run_app.py`，默认加载 `backend/app/desktop_gui.py`。只有传入 `--server` 时才额外启动 Uvicorn。React 前端与 Qt UI 因而形成长期重复实现。

## 3. 主要入口与构建系统

| 范围 | 文件 | 作用 |
|---|---|---|
| Windows 桌面入口 | `desktop/run_app.py` | 初始化运行目录并启动 Qt GUI |
| PyInstaller | `desktop/skillmanage.spec` | 收集 PySide6、FastAPI、httpx 等完整依赖 |
| Qt UI | `backend/app/desktop_gui.py` | 窗口、对话框、表格、后台线程及交互 |
| HTTP API | `backend/app/main.py` | FastAPI 路由和静态前端托管 |
| React UI | `frontend/src/main.tsx` | 浏览器版主界面和全部交互状态 |
| Python 依赖 | `backend/pyproject.toml` | uv 管理的后端和打包依赖 |
| 前端构建 | `frontend/package.json` | Vite + React + TypeScript |

## 4. 当前数据流

1. 启动时创建/迁移 SQLite，并发现 Codex、Claude、OpenCode 默认目录。
2. 同步时扫描 `skills` 和相邻的 `skills.disabled`，解析各目录的 `SKILL.md` frontmatter。
3. active/inactive 切换会真实移动目录；跨 Agent 启用会复制目录；删除会递归删除目录。
4. LLM 分析读取 Skill 内容，调用 OpenAI-compatible Chat Completions，将摘要、分类与标签写回 SQLite。
5. Qt 使用 `QThreadPool/QRunnable` 避免阻塞 UI；HTTP 路线使用 Python 线程和 `ThreadPoolExecutor` 管理批量分析。

## 5. 资源占用基线

- `dist/SkillManage/`：约 684 MB。
- `dist/SkillManage-portable.zip`：约 256 MB。
- `dist/SkillManage/_internal/PySide6`：约 639 MB。
- `Qt6WebEngineCore.dll`：约 196 MB。
- Python/TS 主源码约 4962 行，其中 `backend/app/desktop_gui.py` 为 1624 行。

结论：发行体积的决定因素是 Qt/PySide6 打包，而不是 SQLite、业务数据或 React 静态文件。仅将 Python 业务层改写为 Rust但保留 Qt，无法实现主要目标。

## 6. 推荐目标架构

```text
React + TypeScript
  └─ Tauri typed commands/events
       └─ Rust application layer
            ├─ agent service
            ├─ skill service
            ├─ analysis job service
            ├─ config service
            └─ ports
                 ├─ SQLite repository
                 ├─ Windows filesystem
                 ├─ reqwest LLM client
                 └─ Windows credential/config storage
```

建议 Rust 组件：

- Tauri 2：桌面外壳、IPC、窗口和权限。
- Tokio：异步任务及受控并发。
- reqwest：OpenAI-compatible HTTP 请求。
- rusqlite：复用现有 SQLite 文件和迁移规则；当前规模不需要引入重量级 ORM。
- serde / serde_json / serde_yaml：IPC、LLM 返回和 `SKILL.md` frontmatter。
- thiserror：领域错误；tracing：结构化日志。
- keyring 或 Windows Credential Manager 适配层：保存 API key，避免继续明文写入 `.env`。

## 7. Windows 桌面边界

- 不再提供浏览器访问、Docker Compose、CORS、HTTP 路由和静态文件服务器。
- 使用系统 WebView2；安装器应检查 WebView2 Runtime，并提供 Evergreen bootstrapper 兜底。
- 数据目录继续使用 `%LOCALAPPDATA%/SkillManage/`，优先保持 `skillmanage.db` 原地兼容。
- 文件操作必须防止越界删除、符号链接/junction 绕过、目标覆盖以及部分移动失败。

## 8. 跟踪模式

当前目录不是 Git 仓库，且不存在 `docs/progress/MASTER.md`，因此本次规范驱动重写的任务跟踪模式应采用 `LOCAL_ONLY`。正式实施前建议先初始化 Git，以便所有迁移阶段可以回滚和比较。

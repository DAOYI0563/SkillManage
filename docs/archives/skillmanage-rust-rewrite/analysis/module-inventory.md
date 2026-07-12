# SkillManage 模块清单与 S.U.P.E.R 评估

评分：5=良好，1=严重违背。S=单一职责，U=单向数据流，P=端口优于实现，E=环境无关，R=部件可替换。

| 模块 | 行数 | 当前职责 | 主要依赖 | 复杂度 | S/U/P/E/R |
|---|---:|---|---|---|---|
| `frontend/src/main.tsx` | 580 | React 页面、状态、聚合、筛选、所有命令处理 | React、`api.ts` | 高 | 1/3/2/4/2 |
| `frontend/src/api.ts` | 115 | HTTP DTO 与请求封装 | fetch | 中 | 4/4/3/3/3 |
| `frontend/src/styles.css` | 531 | 全局 UI 样式 | 浏览器 CSS | 中 | 3/4/3/4/3 |
| `backend/app/desktop_gui.py` | 1624 | Qt 组件、状态、线程、主题、业务调用、日志 | PySide6、services | 极高 | 1/2/2/2/1 |
| `backend/app/main.py` | 259 | HTTP 路由、SQL 查询、启动、SPA 托管 | FastAPI、DB、业务模块 | 高 | 1/3/2/2/2 |
| `backend/app/services.py` | 238 | Qt 业务门面、SQL 查询、同步/分析编排 | DB、scanner、llm | 中高 | 2/3/2/3/2 |
| `backend/app/scanner.py` | 356 | 扫描、解析、迁移、复制、移动、删除及 SQL | pathlib、shutil、DB | 高 | 2/3/1/3/2 |
| `backend/app/llm.py` | 471 | 配置、prompt、HTTP、清洗、DB、任务与线程 | httpx、DB、dotenv | 极高 | 1/2/1/2/1 |
| `backend/app/db.py` | 119 | SQLite 路径、schema、迁移、连接事务 | sqlite3 | 中 | 3/4/2/3/3 |
| `backend/app/paths.py` | 186 | Windows/WSL/Linux 路径归一化与默认发现 | pathlib、环境变量 | 高 | 3/4/2/2/3 |
| `backend/app/runtime_paths.py` | 115 | 源码/PyInstaller 数据和资源路径 | sys、os、pathlib | 中 | 3/4/2/1/2 |
| `backend/app/models.py` | 99 | FastAPI/Pydantic DTO | Pydantic | 低 | 5/5/3/3/3 |
| `backend/tests/test_core.py` | 269 | 路径、扫描、状态切换测试 | pytest、Python 实现 | 中 | 4/4/2/3/2 |
| `desktop/run_app.py` | 85 | PyInstaller 路径引导、可选 HTTP 服务、Qt 启动 | Python、Qt、Uvicorn | 中 | 3/3/1/1/1 |
| `desktop/skillmanage.spec` | 76 | PyInstaller 依赖收集 | PyInstaller、完整 PySide6 | 高风险 | 3/4/1/1/1 |

## 关键重复与耦合

### 两套 UI

- React 与 Qt 都实现 Agent 列表、Skill 聚合、搜索/分类、LLM 配置、同步、分析、状态切换和删除。
- Qt 直接调用 `services.py`；React 通过 `main.py` 调用相同底层模块。
- 同一产品行为存在三层重复：HTTP route、service facade、Qt handler。

### 业务与基础设施混合

- `scanner.py` 同时处理领域规则、物理文件操作、SQLite 更新和 FastAPI `HTTPException`。
- `llm.py` 同时处理配置文件、密钥、prompt、网络请求、输出清洗、DB 持久化和任务注册表。
- `main.py` 与 `services.py` 都包含直接 SQL，缺少唯一 repository 边界。

### 并发模型重复

- Qt：`QThreadPool + QRunnable + Signal`。
- LLM 后台任务：daemon thread + `ThreadPoolExecutor` + 全局字典/锁。
- FastAPI 还引入自己的同步/异步执行模型。
- Tauri 重写后可统一为 Tokio task、Semaphore 和 Tauri event。

## 目标模块映射

| Rust/Tauri 目标模块 | 迁移来源 | 说明 |
|---|---|---|
| `domain/agent.rs` | models/db/services | Agent 实体与约束 |
| `domain/skill.rs` | models/scanner | Skill 状态和目录规则 |
| `application/agent_service.rs` | services/main | Agent 用例编排 |
| `application/skill_service.rs` | scanner/services | 同步、切换、复制、删除 |
| `application/analysis_service.rs` | llm.py | 单项与批量 LLM 分析 |
| `ports/repository.rs` | db/main/services | 数据访问 trait |
| `ports/filesystem.rs` | scanner/paths | 文件系统 trait |
| `ports/llm.rs` | llm.py | LLM client trait |
| `infra/sqlite.rs` | db.py | schema 兼容和事务 |
| `infra/windows_fs.rs` | paths/scanner | Windows 路径及安全文件操作 |
| `infra/openai_compat.rs` | llm.py | reqwest 客户端和响应解析 |
| `commands/*.rs` | main.py/api.ts | 薄 Tauri command 适配层 |
| `events.rs` | Qt signals/analysis jobs | 进度、完成、失败事件 |

## 建议前端拆分

- `AppShell`：窗口布局和全局导航。
- `AgentSidebar`：Agent 管理与过滤。
- `SkillToolbar`：搜索、分类、同步、批量动作。
- `SkillGrid` / `SkillCard`：聚合展示。
- `LlmSettingsDialog`：配置和密钥状态。
- `useAgents`、`useSkills`、`useAnalysisJobs`：Tauri command/event 状态。
- `lib/tauri.ts`：唯一 IPC 适配层，UI 不直接了解 Rust 实现。

## S.U.P.E.R 总结

- **S**：最大问题是 `desktop_gui.py`、`llm.py`、`main.tsx` 的多职责。
- **U**：UI 到业务的数据流存在两条路径，状态刷新主要依赖全量重读。
- **P**：文件系统、数据库和 LLM 均无 trait/port，测试必须依赖实现细节。
- **E**：路径逻辑同时支持 Windows/WSL/Linux/PyInstaller，环境分支过多；目标限定 Windows 后可大幅收敛。
- **R**：Qt、FastAPI 与业务逻辑交织，任何 UI 或运行时替换都会牵动大量模块。

# SkillManage Windows Rust/Tauri 重写任务分解

## 概览

- **目标**：以 Tauri 2 + Rust + React/TypeScript 重写 SkillManage，只发布 Windows 桌面版，完整保留现有功能，并支持用户配置的 Windows、本地/网络、WSL UNC 或其他 Windows 可访问路径。
- **总阶段**：6
- **总任务**：33
- **跟踪模式**：`LOCAL_ONLY`
- **总体工作量**：XL
- **迁移原则**：新旧版本并行保留直至验收通过；先建立契约与兼容测试，再迁移写操作和 UI，最后删除旧栈。

## 全局 S.U.P.E.R 约束

- **S**：domain、application、ports、infrastructure、commands 和 UI 各自只承担单一职责。
- **U**：数据流固定为 `React -> Tauri command -> application service -> port -> infrastructure`；事件反向只用于状态通知，不承载业务调用。
- **P**：先定义可序列化 DTO、错误码和 Rust trait，再实现 SQLite、文件系统和 LLM 适配器。
- **E**：禁止硬编码用户名、发行路径、Agent 路径、API 地址或密钥；Windows/WSL 差异集中在文件系统适配器。
- **R**：SQLite、Windows 文件系统、Credential Manager、LLM 客户端和 Tauri UI 均可由 mock 或替代实现替换。

每个任务的验收标准都隐含：其列出的 S.U.P.E.R 原则必须通过 Quick Check。

## Phase 1：契约、基线与 Tauri 骨架

**目标**：冻结现有行为，建立可构建的 Windows Tauri 工程与明确边界。
**前置**：分析文档已完成。
**S.U.P.E.R Focus**：P、U、E。

| ID | 任务 | 优先级 | 工作量 | 依赖 | Lane | SUPER | 验收标准 |
|---|---|---|---|---|---|---|---|
| T1.1 | 初始化 Git 与重写基线快照 | P0 | S | — | A | E,R | 当前源码、SQLite fixture 和发行体积基线可追踪；不提交 `.env`、数据库实数据或构建产物 |
| T1.2 | 创建 Tauri 2 + Rust workspace | P0 | M | T1.1 | A | S,E | 新增 `src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`src-tauri/src/main.rs`；Windows release 可启动现有 React 壳 |
| T1.3 | 定义 IPC DTO、错误码与事件契约 | P0 | M | T1.1 | B | P,U | `src-tauri/src/contracts/` 包含 Agent、Skill、LLM config、job、错误和事件类型；均可 serde 序列化 |
| T1.4 | 建立旧版 golden fixtures 与行为矩阵 | P0 | M | T1.1 | C | P,R | `fixtures/compat/` 覆盖路径、frontmatter、DB schema、active/inactive、离线路径；无私人真实路径 |
| T1.5 | 建立 CI/本地验证命令 | P1 | S | T1.2,T1.3 | A | E | `npm run check`、`cargo fmt --check`、`cargo clippy -- -D warnings`、`cargo test` 可执行 |

### 并行 Lane

| Lane | Tasks | 合并风险 | 主要文件 |
|---|---|---|---|
| A | T1.1,T1.2,T1.5 | 中 | 根配置、`src-tauri/` |
| B | T1.3 | 低 | `src-tauri/src/contracts/` |
| C | T1.4 | 低 | `fixtures/compat/`、测试说明 |

## Phase 2：核心领域、SQLite 与路径系统

**目标**：完成不依赖 UI/网络的核心逻辑和现有数据兼容。
**前置**：Phase 1。
**S.U.P.E.R Focus**：S、P、R。

| ID | 任务 | 优先级 | 工作量 | 依赖 | Lane | SUPER | 验收标准 |
|---|---|---|---|---|---|---|---|
| T2.1 | 实现 domain 实体和状态规则 | P0 | M | T1.3 | A | S,U | `domain/agent.rs`、`domain/skill.rs` 不依赖 Tauri、SQLite 或 Windows API |
| T2.2 | 定义 repository/filesystem/config ports | P0 | M | T1.3 | A | P,R | `ports/` trait 覆盖查询、事务、扫描、复制、移动、删除、密钥和 LLM |
| T2.3 | 实现 SQLite repository 与兼容迁移 | P0 | L | T2.1,T2.2,T1.4 | B | P,E,R | 原数据库只读打开、迁移、写回测试通过；升级前创建时间戳备份 |
| T2.4 | 实现 Windows/UNC/WSL 路径规范化 | P0 | L | T2.2,T1.4 | C | S,E | 支持盘符、UNC、`wsl.localhost`、中文、空格、长路径；保存显示路径与比较键 |
| T2.5 | 实现路径可用性和离线状态 | P0 | M | T2.4 | C | U,E | 不可访问路径返回结构化 offline/error，不误删 DB 记录 |
| T2.6 | 迁移默认 Agent 发现逻辑 | P1 | M | T2.4 | C | S,E | Windows 用户目录与可选 WSL 路径发现有明确规则；不猜测不存在的发行版 |

### 并行 Lane

| Lane | Tasks | 合并风险 | 主要文件 |
|---|---|---|---|
| A | T2.1,T2.2 | 中 | `domain/`、`ports/` |
| B | T2.3 | 低 | `infra/sqlite/` |
| C | T2.4,T2.5,T2.6 | 中 | `infra/windows_fs/` |

## Phase 3：Skill 文件操作与同步引擎

**目标**：安全迁移扫描、解析、状态切换、复制和删除。
**前置**：Phase 2。
**S.U.P.E.R Focus**：U、P、R。

| ID | 任务 | 优先级 | 工作量 | 依赖 | Lane | SUPER | 验收标准 |
|---|---|---|---|---|---|---|---|
| T3.1 | 实现 `SKILL.md` frontmatter/parser | P0 | M | T2.1,T1.4 | A | S,R | 与 Python fixture 输出一致；非法 YAML 降级行为明确 |
| T3.2 | 实现扫描与索引同步 | P0 | L | T2.3,T2.4,T3.1 | A | U,P | 同时扫描 `skills`/`skills.disabled`；离线路径不清库；事务一致 |
| T3.3 | 实现 active/inactive 安全移动 | P0 | L | T2.3,T2.4 | B | P,R | 直接子目录校验、冲突处理、跨卷 copy-verify-delete、失败补偿均测试通过 |
| T3.4 | 实现跨 Agent 安全复制 | P0 | M | T3.3 | B | S,R | 禁止覆盖、验证 `SKILL.md`、复制失败不产生半成品索引 |
| T3.5 | 实现永久删除安全闸 | P0 | L | T3.3 | B | S,E | 拒绝根目录、`.system`、junction/symlink 越界；UI 必须传确认 token |
| T3.6 | 完成与 Python 版本的差分测试 | P0 | M | T3.2,T3.3,T3.4,T3.5 | C | R | golden fixtures 上扫描和状态结果一致；安全增强差异有文档 |

## Phase 4：LLM、配置与后台任务

**目标**：完整保留 LLM 配置、单项/批量分析和进度展示。
**前置**：Phase 2；可与 Phase 3 后半部分部分并行。
**S.U.P.E.R Focus**：P、E、R。

| ID | 任务 | 优先级 | 工作量 | 依赖 | Lane | SUPER | 验收标准 |
|---|---|---|---|---|---|---|---|
| T4.1 | 实现非敏感配置存储和 Credential Manager | P0 | L | T2.2 | A | E,R | API key 不写 SQLite/日志；可从旧 `.env` 一次性导入 |
| T4.2 | 实现 OpenAI-compatible LLM adapter | P0 | L | T2.2,T4.1 | B | P,R | base URL 两种形式兼容；超时、HTTP、JSON、字段清洗错误结构化 |
| T4.3 | 实现分析 application service | P0 | M | T2.3,T3.1,T4.2 | B | U,S | prompt/清洗/持久化分离；单 Skill 分析有单元测试 |
| T4.4 | 实现 Tokio 批量 job 管理器 | P0 | L | T4.3 | C | U,R | Semaphore 并发、取消、退出清理、去重、部分成功和状态查询完整 |
| T4.5 | 实现 Tauri 进度事件 | P1 | M | T1.3,T4.4 | C | P,U | 前端可订阅 queued/running/progress/completed/failed/cancelled，并可重新查询状态 |

## Phase 5：React UI 接入与产品验收

**目标**：复用并重构 React UI，替换 HTTP API，达到完整功能一致。
**前置**：Phase 3、Phase 4。
**S.U.P.E.R Focus**：S、U、P。

| ID | 任务 | 优先级 | 工作量 | 依赖 | Lane | SUPER | 验收标准 |
|---|---|---|---|---|---|---|---|
| T5.1 | 创建唯一 Tauri IPC 前端适配层 | P0 | M | T3.6,T4.5 | A | P,R | `frontend/src/lib/tauri.ts` 隔离 `invoke/listen`，组件不直接调用 Tauri API |
| T5.2 | 拆分 `main.tsx` 和状态 hooks | P0 | L | T5.1 | A | S,U | 主文件仅装配；Agent、Skill、Job、配置状态分离，无重复全量刷新逻辑 |
| T5.3 | 完成路径/离线/错误交互 | P0 | M | T5.2 | B | U,E | Windows、UNC、WSL 路径显示清晰；离线可重试且不显示为已删除 |
| T5.4 | 完成破坏性操作确认与批量操作 | P0 | M | T5.2,T3.5 | B | P,U | 删除确认显示精确目录；部分失败逐项呈现；双击/重复提交防护 |
| T5.5 | 完成 LLM 设置、进度、取消和恢复展示 | P0 | M | T5.2,T4.5 | C | U,P | 单项和批量分析、进度、错误、取消均达到功能一致 |
| T5.6 | 建立前端测试与 Windows E2E 冒烟测试 | P0 | L | T5.3,T5.4,T5.5 | D | R,E | 组件/适配层测试和关键桌面流程自动化通过 |

## Phase 6：发行、性能与旧栈退役

**目标**：构建可升级的 Windows 正式版本并移除旧运行时。
**前置**：Phase 5。
**S.U.P.E.R Focus**：E、R。

| ID | 任务 | 优先级 | 工作量 | 依赖 | Lane | SUPER | 验收标准 |
|---|---|---|---|---|---|---|---|
| T6.1 | 配置 Windows 安装器、portable 与 WebView2 策略 | P0 | L | T5.6 | A | E,R | MSI/NSIS 或等价产物可安装升级；缺失 WebView2 有明确处理 |
| T6.2 | 数据升级、回滚与旧配置导入 | P0 | L | T4.1,T5.6 | B | E,R | 首启自动备份；失败可回滚；不泄露旧 API key |
| T6.3 | Release 性能与体积验收 | P0 | M | T6.1,T6.2 | C | E | portable 压缩包 ≤30 MB；冷启动和内存目标在 Windows 实测并记录 |
| T6.4 | 安全审计与全量回归 | P0 | L | T6.3 | C | S,U,P,E,R | 文件越界、凭据、日志脱敏、依赖、SQLite、LLM、WSL/UNC 测试通过 |
| T6.5 | 删除 Python/Qt/FastAPI/旧构建链并更新文档 | P1 | M | T6.4 | A | S,R | 删除旧运行时代码和构建产物引用；README 只保留 Windows Tauri 流程 |

## 全局完成定义

1. 所有 33 个任务完成并记录 telemetry。
2. Windows 本地、UNC 和 WSL UNC fixture 全部通过。
3. 现有 SQLite 数据可无损升级和回滚。
4. 功能与现有版本一致，且不再启动 Python/HTTP/Qt 运行时。
5. Windows Release 构建达到体积、启动和内存目标，或有实测证据支持调整指标。

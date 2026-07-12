# Rust / Tauri 架构与模块边界

## 当前模块图

```text
src-tauri/src/
├── main.rs                 # Windows binary 的最小入口
├── lib.rs                  # 模块声明、AppState 装配、Tauri handler 注册
├── contracts/mod.rs        # serde IPC DTO 与事件载荷
├── domain/skill.rs         # Skill 识别与 SKILL.md frontmatter 规则
├── application/jobs.rs     # 分析任务状态、并发、取消与事件编排
├── ports/mod.rs            # FileSystem、SecretStore trait
├── infra/
│   ├── db.rs               # SQLite schema、迁移与 repository
│   ├── filesystem.rs       # Windows/UNC/WSL 路径与安全文件操作
│   ├── scanner.rs          # 扫描、状态切换、复制和删除用例
│   ├── config.rs           # settings、旧 .env 导入、Credential Manager
│   └── llm.rs              # OpenAI-compatible 请求、清洗与分析持久化
├── commands/mod.rs         # Tauri IPC 适配层
└── error.rs                # 稳定错误类别与 IPC 序列化
```

依据：`src-tauri/src/lib.rs` 的模块声明与 `README.md` 项目结构。

## 数据流

主路径是：

```text
React handler
  -> frontend/src/api.ts
  -> #[tauri::command]
  -> AppState 中的 service/repository/config
  -> filesystem / SQLite / Credential Manager / LLM
  -> serde contract 或 AppError
  -> React state
```

后台分析还会通过 `JobManager -> AppHandle.emit("analysis-progress", AnalyzeJob)` 反向发送状态事件。事件只能通知状态，不能作为从 UI 调用业务的反向依赖。

## `AppState` 装配

`src-tauri/src/lib.rs` 的 `AppState::initialize()` 是进程级依赖装配点：

- 解析 `%LOCALAPPDATA%/SkillManage` 数据根。
- 初始化 `SqliteRepository`、schema 和默认 Agents。
- 创建 `ConfigStore`、`SkillEngine`、`LlmService` 和 `JobManager`。
- 将 state 交给 `tauri::Builder::manage()`。

新增长生命周期依赖时，在此装配并通过构造函数传入；不要在 command 或领域函数中创建第二个数据库路径、HTTP client 或配置根。

## 模块职责

### Contracts

拥有跨 IPC/事件边界的可序列化数据形状。不得包含数据库连接、文件句柄、Tauri state 或 reqwest response。

### Domain

拥有不依赖 UI、数据库或网络的业务规则。当前 `domain/skill.rs` 负责 `.system` 排除、Skill 目录识别和 frontmatter 解析。

现状提醒：`domain/skill.rs` 仍直接读取文件并使用 `AppError`。这是小型迁移后实现，不代表可以把 SQLite、Tauri 或网络继续引入 domain。新增复杂规则时把 I/O 放在外层，将纯解析/校验保留在 domain。

### Application

拥有跨多个操作的用例与状态机，例如分析任务的开始、取消、进度和终态。应用层应面向 contract/port，而不是传播外部框架类型。

现状提醒：`application/jobs.rs` 直接引用 `SqliteRepository`、`LlmService` 和 `AppHandle`。新用例不得继续扩大这种具体依赖；出现第二种实现或测试困难时先提取 port/event sink。

### Ports

定义可替换外部能力。当前有 `FileSystem` 与 `SecretStore`。只有存在真实替换边界或需要隔离测试时才新增 trait，避免为单个纯函数创建抽象。

### Infrastructure

拥有 rusqlite、文件系统、Windows 凭据、reqwest、配置文件和外部格式适配。平台特有行为应留在这里。

### Commands

负责 Tauri 参数/状态适配、轻量入口校验、调用用例并返回 contract。不得演变为 SQL、文件遍历、prompt 生成或 UI 文案中心。

## 依赖方向

新代码的目标方向：

```text
commands -> application/domain/contracts/ports
application -> domain/contracts/ports
infra -> domain/contracts/ports
domain -> contracts/error-compatible pure types
```

- domain 禁止依赖 Tauri、rusqlite、reqwest、keyring 或 Windows API。
- commands 可以引用 Tauri，但内部 service/domain 不应接收 `State<'_>`。
- infra 可实现 port，port 不引用具体 infra。
- contracts 不引用其他运行时层。
- 不允许循环模块依赖。

## Windows-only 的含义

- 产品只支持 Windows，不要求恢复 Linux/Docker 运行时。
- 盘符、网络盘、UNC、`\\wsl.localhost\...`、中文、空格和长路径都是正常用户输入。
- 非 Windows 分支只用于让部分单元测试或开发工具可运行，不能成为另一套产品逻辑。
- 平台差异、环境变量和默认目录集中在 adapter/装配层；不得硬编码用户名、发行版名、API 地址或本机路径。

## 新模块判断

创建文件前应能用一句话描述其职责。优先按以下方式扩展：

- 新 DTO/事件载荷 -> `contracts/`。
- 新纯规则 -> `domain/`。
- 新跨步骤用例/状态机 -> `application/`。
- 新可替换外部能力 -> `ports/` + `infra/<adapter>.rs`。
- 新 IPC 入口 -> `commands/`，并同步注册与前端。

不要创建同时拥有 HTTP、SQL、文件 I/O、配置和 job 状态的“manager”巨石；旧 Python `legacy/python/backend/app/llm.py` 与 `desktop_gui.py` 正是需要避免的反例。

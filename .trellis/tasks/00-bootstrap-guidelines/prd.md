# 为当前 SkillManage 仓库建立 Trellis 编码规范

## 目标

基于当前已经完成的 Windows-only Tauri 2 + Rust + React/TypeScript 代码，重写 `.trellis/spec/`，让后续 AI 开发与审查遵循本仓库的真实结构、边界、安全约束和验证方式，而不是沿用 Trellis 初始化模板或迁移前的 Python/Qt 架构。

## 背景与已确认事实

- 当前产品运行时是 React/Vite UI + Tauri IPC + Rust；`legacy/python/` 仅用于迁移对照，不参与构建或运行。证据见 `README.md`、`src-tauri/tauri.conf.json` 和 `reports/rewrite-verification.md`。
- 前端唯一 Tauri `invoke/listen` 边界是 `frontend/src/api.ts`。类型、命令名、参数映射与错误转换集中在该文件。
- 前端当前使用 React 内建的 `useState`、`useMemo` 和 `useEffect`，没有外部状态库或自定义 hook 目录。应用级编排主要位于 `frontend/src/main.tsx`，可复用展示组件位于 `frontend/src/components/`，纯派生逻辑位于 `frontend/src/skill-groups.ts`。
- Rust 代码按 `contracts/`、`domain/`、`application/`、`ports/`、`infra/`、`commands/` 组织，入口和共享状态位于 `src-tauri/src/lib.rs`。
- IPC DTO 使用 serde 可序列化类型；后端错误统一经 `AppError` 序列化为 `{ code, message }`；阻塞文件系统和 SQLite 操作由异步 command 放入 `spawn_blocking`。
- Windows 路径、离线索引保留、直接子目录边界、`.system` 排除、符号链接/junction 拒绝、跨卷移动补偿、SQLite 迁移备份和凭据隔离是项目级安全契约。
- 当前前端没有自动化测试；现有前端门禁是 TypeScript typecheck 与 Vite build。Rust 在源码模块内维护 16 个测试，并通过 Windows 专用脚本执行 fmt、check、clippy 和 test。
- GitNexus 与 ABCoder 在当前环境未安装或未配置。本次架构分析使用 Fast-Context 语义检索、`rg` 二次定位、清单/配置检查和代表性源码逐文件读取完成。

## 范围

### 包含

- 重写 `.trellis/spec/frontend/` 中所有占位模板，使用真实文件、符号和本地约定。
- 新增 `.trellis/spec/rust-tauri/`，覆盖 Rust/Tauri 架构、contracts/commands/errors、持久化与路径安全、LLM/后台任务及测试门禁。
- 新增 `.trellis/spec/cross-layer/`，记录 React API、Tauri command、serde DTO、错误与事件之间的跨层契约。
- 更新各目录 `index.md`，使索引与最终文件集合一致。
- 删除模板措辞、空标题、占位符以及与当前仓库不符的旧路径或旧架构描述。

### 不包含

- 不修改 `frontend/src/`、`src-tauri/src/` 或其他产品代码。
- 不修复本次取证中发现的产品缺陷或技术债；只把可执行约束与已知反模式写入规范。
- 不改变 `.trellis/config.yaml` 的单仓库模式；规范按真实运行层组织，不把当前工程强行改造成 Trellis monorepo package 结构。
- 不把 `legacy/python/` 的写法描述为新代码范例。
- 不重新设计产品架构、数据库 schema、IPC API 或 UI。

## 需求

### R1：规范必须以当前源码为事实来源

- 每条重要规则至少引用一个真实源码、测试、配置或项目文档路径。
- 优先引用重复模式；若规则来自强制项目契约，必须明确标注其依据，例如 `README.md`、`docs/progress/MASTER.md` 或项目级 Rust/Tauri 约束。
- 不得把迁移计划中的目标文件误写成现存文件，例如不得声称 `frontend/src/lib/tauri.ts` 已存在。

### R2：前端规范必须覆盖真实开发面

- 目录与职责：`main.tsx`、`api.ts`、`skill-groups.ts`、`components/`、`styles.css`、静态图标。
- 组件与 props：具名函数组件、文件内 `Props`、回调向上交互、可访问性属性和禁用态。
- 状态与 effects：本地状态、应用编排状态、派生状态、选择集合、异步 busy/loading/error/message 处理及 effect 清理。
- 类型与 IPC：严格 TypeScript、snake_case DTO 字段、camelCase Tauri 参数映射、联合字面量、`unknown` 错误归一化。
- 质量：唯一 IPC 边界、破坏性操作确认、逐项批量结果、无外部状态库、当前测试门禁与已知缺口。

### R3：Rust/Tauri 规范必须覆盖真实边界与安全契约

- 描述模块依赖与 `AppState` 装配方式，并区分当前实现与未来新增代码必须遵守的 S.U.P.E.R 约束。
- 说明 serde contracts、稳定错误码、薄 command、同步/异步边界和 `spawn_blocking` 使用条件。
- 说明 repository 是 SQL 所有者、迁移前备份、事务场景、状态兼容和测试 fixture。
- 说明 Windows/UNC/WSL UNC 路径表示、直接子目录管理边界、离线语义、链接拒绝及 copy-verify-delete 补偿。
- 说明配置/密钥分离、OpenAI-compatible URL/JSON 兼容、受控并发、取消 token、进度事件和显式启用的真实网络测试。

### R4：跨层规范必须定义可核对的数据流

- 映射 `frontend/src/api.ts` 的命令到 `src-tauri/src/commands/mod.rs` 与 `src-tauri/src/lib.rs` 注册表。
- 说明 DTO 字段、空值、状态字符串、命令参数命名和 `{ code, message }` 错误载荷的同步要求。
- 说明 `analysis-progress` 事件与查询轮询均以 `AnalyzeJob` contract 为准。
- 明确 UI 不读取数据库、文件系统或 LLM 实现细节，Rust contract 变更必须同步前端类型与调用层。

### R5：规范树必须可导航、可验证

- 每个层目录都有 `index.md`，且仅列出实际存在的规范文件。
- `.trellis/spec/` 中不得残留 `To be filled`、`TODO: fill`、`placeholder` 或模板注释。
- 所有相对 Markdown 链接必须指向存在的文件。
- 规范以中文编写，以匹配本仓库的 README、设计文档和 UI 文案；代码标识符保持原样。

## 验收标准

- [x] `.trellis/spec/frontend/` 的六个现有模板已全部替换为项目专用内容，并保留与真实前端结构相符的文件集合。
- [x] `.trellis/spec/rust-tauri/` 已建立，覆盖架构、边界、安全、异步任务和测试。
- [x] `.trellis/spec/cross-layer/` 已建立，覆盖 IPC、错误和事件的端到端契约。
- [x] 每个重要规则都有真实路径依据，且未把 `legacy/python/` 当作当前实现。
- [x] 所有 `index.md` 与最终文件集合一致，所有相对链接有效。
- [x] 占位符与模板说明扫描结果为空。
- [x] `uv run --no-project python ./.trellis/scripts/get_context.py --mode packages` 能识别最终规范层。
- [x] 本任务的持久化编辑仅涉及 `.trellis/spec/` 和 `.trellis/tasks/00-bootstrap-guidelines/`；验证生成的 `frontend/dist/` 与 `src-tauri/target/` 均由 `.gitignore` 忽略。

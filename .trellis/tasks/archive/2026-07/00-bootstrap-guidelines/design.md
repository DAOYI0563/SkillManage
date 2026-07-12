# Trellis 规范引导设计

## 1. 设计结论

保持 Trellis 的单仓库模式，在 `.trellis/spec/` 下按运行层组织规范：

```text
.trellis/spec/
├── frontend/          # React/TypeScript UI
├── rust-tauri/        # Rust core、Tauri commands 与基础设施
├── cross-layer/       # IPC DTO、错误、事件和端到端数据流
└── guides/            # Trellis 通用思考指南，默认不改
```

当前 `frontend/` 是单仓库规范层，而不是 Trellis package。新增 `rust-tauri/` 与 `cross-layer/` 后，`get_context.py --mode packages` 应把三者都列为 spec layers。

## 2. 为什么不配置 Trellis packages

- `frontend/` 是独立 npm 包，`src-tauri/` 是 Rust crate，但根 `package.json`、Tauri 构建和发布脚本把它们作为一个桌面产品共同编排。
- 当前没有 npm workspace、Cargo workspace 或独立 Git 仓库边界。
- 配置 `packages:` 会要求把规范重排为 `.trellis/spec/<package>/<layer>/`，增加一层与实际维护方式不一致的抽象。
- 因此本任务只扩展 spec layer，不修改 `.trellis/config.yaml`。

## 3. 前端规范文件设计

保留现有六个文件名，避免无价值重命名，但彻底替换模板内容：

| 文件 | 主要内容 | 关键证据 |
|---|---|---|
| `directory-structure.md` | 当前目录职责、何时新增 component/helper/hook | `frontend/src/main.tsx`、`frontend/src/api.ts`、`frontend/src/skill-groups.ts` |
| `component-guidelines.md` | 具名组件、文件内 Props、回调、禁用态、键盘与 ARIA、全局 CSS 类 | `components/SkillCard.tsx`、`components/SystemSettingsDialog.tsx` |
| `hook-guidelines.md` | 当前只用内建 hooks、effect 依赖/清理、抽取自定义 hook 的门槛 | `main.tsx`、`SystemSettingsDialog.tsx` |
| `state-management.md` | 应用状态、本地草稿、派生状态、Set 不可变更新、异步状态与刷新 | `main.tsx`、`skill-groups.ts` |
| `type-safety.md` | strict TS、DTO/联合类型、命令参数映射、错误归一化、禁用 `any` | `api.ts`、`frontend/tsconfig.json` |
| `quality-guidelines.md` | IPC 单入口、破坏性操作、批量操作、可访问性、现有门禁与无前端测试的事实 | `main.tsx`、组件、`package.json`、README |

`frontend/index.md` 将删除模板说明和英文强制语句，改为项目导航及“何时阅读”说明。

## 4. Rust/Tauri 规范文件设计

新建以下文件：

| 文件 | 主要内容 | 关键证据 |
|---|---|---|
| `architecture.md` | 模块职责、依赖方向、`AppState` 装配、Windows-only 边界、legacy 排除 | `src-tauri/src/lib.rs`、各 `mod.rs`、README |
| `contracts-commands-errors.md` | serde DTO、`AppError`、command 参数转换、注册表、阻塞边界 | `contracts/mod.rs`、`error.rs`、`commands/mod.rs`、`lib.rs` |
| `persistence-and-filesystem.md` | SQLite owner、迁移备份、事务、路径存储、离线语义、移动/复制/删除安全 | `infra/db.rs`、`infra/filesystem.rs`、`infra/scanner.rs` |
| `configuration-llm-jobs.md` | settings/credential 分离、LLM 兼容与清洗、Semaphore、取消、事件 | `infra/config.rs`、`infra/llm.rs`、`application/jobs.rs` |
| `testing-and-quality.md` | 模块内测试、临时目录、Windows 条件测试、真实 fixture 开关、fmt/check/clippy/test | Rust 测试模块、`scripts/check-rust-windows.cmd` |

`rust-tauri/index.md` 负责导航，并明确当前代码存在少量直接基础设施依赖；新代码仍须遵守项目 S.U.P.E.R 标准，不能把现状中的耦合扩散成新惯例。

## 5. 跨层规范文件设计

新建：

- `cross-layer/ipc-data-flow.md`：描述 `React handler -> api.command -> Tauri command -> AppState service/repository -> serde result -> React state`，并覆盖错误与 `analysis-progress` 事件。
- `cross-layer/index.md`：导航和变更检查表。

跨层文档将特别说明：

- Rust contract 字段保持 snake_case，Tauri command 的 JavaScript 参数按前端 `api.ts` 显式映射为 camelCase。
- 新增/修改 command 时必须同步四处：Rust command、`generate_handler!` 注册、前端类型/封装、调用者。
- 状态字符串是兼容契约，不允许前后端各自发明不同枚举值。
- UI 只消费稳定错误 `message` 展示，业务分支需要稳定 `code`，不得匹配 Rust debug 字符串。

## 6. 事实与规范的表达方式

规范会区分两类陈述：

1. **当前已验证模式**：直接引用真实文件，例如 `frontend/src/api.ts` 是唯一 IPC 入口。
2. **项目强制约束**：来自 README、安全验证、重写进度与 S.U.P.E.R 标准，例如新 domain 逻辑不得引入 Tauri/SQLite 依赖。

若当前实现尚未完全达到强制约束，文档会明确标为“现存热点/不要继续扩散”，而不是伪装成已经普遍采用的模式。

## 7. 兼容与风险

### 主要风险

- 把迁移规划文档当成当前源码，记录不存在的路径或已退役的 Python 架构。
- 只描述前端，导致后续 Rust 修改没有规范上下文。
- 把 `main.tsx` 或 `application/jobs.rs` 的现存集中式实现误写成应继续复制的最佳实践。
- 对 Windows/UNC/WSL 路径、安全删除和离线索引只写泛化建议，遗漏本项目的具体不变量。
- 索引与文件集合不一致，导致后续任务无法自动发现规范。

### 控制措施

- 所有重要规则以当前源码二次核验；迁移文档只用于解释约束来源。
- 每个规范文件包含“参考实现”和“禁止/避免”部分。
- 最终运行占位符、路径引用、索引和 Trellis layer 发现检查。
- 不修改产品代码，因此回滚仅需恢复 `.trellis/spec/` 与本任务规划文件。

## 8. 分析工具说明

当前环境未发现 GitNexus 或 ABCoder 可执行文件/MCP 工具。仓库结构较小，本次使用以下替代链路完成等价取证：

1. Fast-Context 进行整体、前端和 Rust 三次语义检索。
2. 根据建议关键词使用 `rg` 二次定位。
3. 阅读 manifests、构建脚本、验证报告和全部关键 Rust 模块。
4. 阅读前端 API、派生模型、组件、应用编排和样式实现。

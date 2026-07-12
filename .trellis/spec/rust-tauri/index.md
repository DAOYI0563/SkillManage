# Rust / Tauri 开发规范

本目录描述 SkillManage 当前 Windows-only Rust/Tauri 后端。源码根是 `src-tauri/src/`，运行时入口是 `src-tauri/src/main.rs -> skillmanage_lib::run()`，共享依赖在 `src-tauri/src/lib.rs` 的 `AppState` 中装配。

## 规范索引

| 文档 | 何时阅读 |
|---|---|
| [架构与模块边界](./architecture.md) | 新增模块、服务、port、infra 或调整依赖方向时 |
| [Contracts、Commands 与错误](./contracts-commands-errors.md) | 修改 IPC DTO、Tauri command、错误码或阻塞边界时 |
| [持久化、路径与文件安全](./persistence-and-filesystem.md) | 修改 SQLite、扫描、移动、复制、删除或 Windows 路径时 |
| [配置、LLM 与后台任务](./configuration-llm-jobs.md) | 修改 settings、凭据、网络请求、并发、取消或进度事件时 |
| [测试与质量门禁](./testing-and-quality.md) | 写测试、准备评审、Windows 构建或发布验证时 |

## Pre-Development Checklist

开始 Rust/Tauri 修改前：

- [ ] 阅读 [架构与模块边界](./architecture.md) 与 [测试和质量门禁](./testing-and-quality.md)。
- [ ] 涉及 command/DTO/error 时阅读 [Contracts、Commands 与错误](./contracts-commands-errors.md) 及 [跨层 IPC 规范](../cross-layer/index.md)。
- [ ] 涉及 SQLite/文件时阅读 [持久化、路径与文件安全](./persistence-and-filesystem.md)。
- [ ] 涉及配置、LLM、Tokio 或 event 时阅读 [配置、LLM 与后台任务](./configuration-llm-jobs.md)。
- [ ] 搜索现有 trait、repository、contract 和 helper，避免新增第二个事实来源。
- [ ] 确认 Windows、UNC、WSL UNC、离线和旧数据库兼容是否受影响。

## Quality Check

完成 Rust/Tauri 修改后：

- [ ] 阅读并逐项执行 [测试与质量门禁](./testing-and-quality.md) 的检查表。
- [ ] 按改动重新阅读本目录对应专题；涉及 IPC 时同时核对 [跨层 IPC 规范](../cross-layer/index.md)。
- [ ] 在 Windows 运行 `scripts/check-rust-windows.cmd`；跨层修改同时运行前端 typecheck/build。
- [ ] 核对 S.U.P.E.R、阻塞边界、敏感信息、补偿路径与默认测试无真实外部依赖。
- [ ] Release、installer、真实 UNC/WSL 或性能结论只使用真实 Windows 证据。

## S.U.P.E.R 强制约束

- **Single Purpose**：模块、文件、函数只有一个可描述职责。
- **Unidirectional Flow**：`React -> command -> application/service -> port -> infra`；domain 不反向依赖外层。
- **Ports over Implementation**：跨模块 I/O 使用显式、可序列化 contract；可替换依赖优先 trait。
- **Environment-Agnostic**：本项目只发布 Windows，但平台差异与用户路径必须隔离在 adapter/config 中，不硬编码用户或机器。
- **Replaceable Parts**：SQLite、文件系统、凭据、LLM 和 UI 的更换不应级联修改无关层。

当前源码仍有少量迁移后热点，例如 `application/jobs.rs` 直接依赖具体 infra，`infra/scanner.rs` 仍执行部分 SQL。规范会如实标注这些现状；新代码不得复制或扩大它们。

## 事实来源优先级

1. 当前 `src-tauri/src/`、测试与构建脚本。
2. `README.md`、`reports/rewrite-verification.md` 中已验证的不变量。
3. `docs/progress/MASTER.md` 和任务分解中的强制架构约束。
4. `legacy/python/` 只用于兼容对照和反例，不是新实现范例。

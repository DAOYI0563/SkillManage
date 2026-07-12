# Phase 1: 契约、基线与 Tauri 骨架

**Goal**: 冻结现有行为并建立可构建的 Windows Tauri 工程。
**Status**: Complete

## Tasks

- [x] **T1.1** 初始化 Git 与重写基线快照（P0/S）
  - Acceptance: 排除 `.env`、实数据库和构建产物；源码、fixtures 和体积基线可追踪。
- [x] **T1.2** 创建 Tauri 2 + Rust workspace（P0/M）
  - Acceptance: Windows Release 壳可启动现有 React 页面。
- [x] **T1.3** 定义 IPC DTO、错误码与事件契约（P0/M）
  - Acceptance: contracts 可 serde 序列化且不依赖基础设施。
- [x] **T1.4** 建立旧版 golden fixtures 与行为矩阵（P0/M）
  - Acceptance: 覆盖路径、DB、frontmatter、状态与离线场景，无私人数据。
- [x] **T1.5** 建立 CI/本地验证命令（P1/S）
  - Acceptance: 前端检查、fmt、clippy、cargo test 可重复执行。

## Phase Notes

禁止在 contracts 和 fixtures 冻结前实现破坏性文件操作。

## Phase Completion Checklist
- [x] 所有任务完成
- [x] MASTER.md 计数和 telemetry 已更新
- [x] Current Status 已指向 Phase 2

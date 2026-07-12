# Phase 4: LLM、配置与后台任务

**Goal**: 完整保留配置、单项/批量 AI 分析、进度与取消。
**Status**: Complete

## Tasks
- [x] **T4.1** 配置与 Windows Credential Manager（P0/L）— 密钥不进入 SQLite/日志，可导入旧 `.env`。
- [x] **T4.2** OpenAI-compatible adapter（P0/L）— URL、超时、HTTP、JSON 和清洗错误可测试。
- [x] **T4.3** 分析 application service（P0/M）— prompt、清洗、持久化职责分离。
- [x] **T4.4** Tokio 批量 job manager（P0/L）— 并发、取消、去重、退出清理与部分成功完整。
- [x] **T4.5** Tauri 进度事件（P1/M）— 事件和状态查询可恢复 UI。

## Phase Notes
后台任务不得依赖进程外 HTTP server，不允许明文记录请求密钥。

## Phase Completion Checklist
- [x] 所有任务完成
- [x] MASTER.md 计数和 telemetry 已更新
- [x] Current Status 已指向 Phase 5

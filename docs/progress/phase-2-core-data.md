# Phase 2: 核心领域、SQLite 与路径系统

**Goal**: 建立 UI/网络无关的领域核心并兼容现有数据与任意 Windows 可访问路径。
**Status**: Complete

## Tasks
- [x] **T2.1** Domain 实体和状态规则（P0/M）— 核心无 Tauri/SQLite/Windows 依赖。
- [x] **T2.2** Repository/filesystem/config ports（P0/M）— trait 完整且可 mock。
- [x] **T2.3** SQLite repository 与兼容迁移（P0/L）— 旧 DB 备份、迁移、回滚测试通过。
- [x] **T2.4** Windows/UNC/WSL 路径规范化（P0/L）— 盘符、UNC、WSL、中文、长路径通过。
- [x] **T2.5** 路径可用性和离线状态（P0/M）— 离线不清理 DB 数据。
- [x] **T2.6** 默认 Agent 发现逻辑（P1/M）— 不猜测不存在路径或 WSL 发行版。

## Phase Notes
显示路径与内部比较键应分离；用户填入的根目录是管理边界。

## Phase Completion Checklist
- [x] 所有任务完成
- [x] MASTER.md 计数和 telemetry 已更新
- [x] Current Status 已指向 Phase 3

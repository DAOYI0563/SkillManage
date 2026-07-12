# Phase 6: 发行、性能与旧栈退役

**Goal**: 发布可升级、可回滚、资源达标的 Windows 正式版。
**Status**: Complete

## Tasks
- [x] **T6.1** Windows 安装器、portable 与 WebView2 策略（P0/L）— 安装升级和缺失 Runtime 处理通过。
- [x] **T6.2** 数据升级、回滚与旧配置导入（P0/L）— 自动备份，失败可恢复，不泄露密钥。
- [x] **T6.3** Release 性能与体积验收（P0/M）— ≤30 MB 压缩包，并记录启动/内存实测。
- [x] **T6.4** 安全审计与全量回归（P0/L）— 文件、凭据、日志、依赖、DB、LLM、WSL/UNC 全部通过。
- [x] **T6.5** 删除旧栈并更新文档（P1/M）— Python/Qt/FastAPI/旧构建链退役。

## Phase Notes
只有 T6.4 通过后才能删除旧版对照实现。

## Phase Completion Checklist
- [x] 所有任务完成
- [x] MASTER.md 计数和 telemetry 已更新
- [x] 触发 Phase 7 Archive

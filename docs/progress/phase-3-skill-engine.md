# Phase 3: Skill 文件操作与同步引擎

**Goal**: 安全迁移扫描、解析、切换、复制和删除。
**Status**: Complete

## Tasks
- [x] **T3.1** `SKILL.md` parser（P0/M）— 与旧版 fixture 兼容。
- [x] **T3.2** 扫描与索引同步（P0/L）— active/inactive、离线和事务语义正确。
- [x] **T3.3** active/inactive 安全移动（P0/L）— 跨卷 copy-verify-delete 和补偿通过。
- [x] **T3.4** 跨 Agent 安全复制（P0/M）— 不覆盖、不留半成品。
- [x] **T3.5** 永久删除安全闸（P0/L）— 越界、根目录、`.system`、reparse point 防护通过。
- [x] **T3.6** Python/Rust 差分测试（P0/M）— golden 行为一致，安全增强差异有记录。

## Phase Notes
M3 完成前不得让 Rust 版本操作用户真实 Skill 目录。

## Phase Completion Checklist
- [x] 所有任务完成
- [x] MASTER.md 计数和 telemetry 已更新
- [x] Current Status 已指向 Phase 4

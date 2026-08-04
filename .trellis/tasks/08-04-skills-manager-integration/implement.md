# Implementation Plan: 融合 skills-manager 有益功能

## Phase 0: Planning Gate

- [x] 用户审核 `prd.md`、`design.md` 和本文件。
- [x] 用户明确批准后执行 `python3 ./.trellis/scripts/task.py start`，再进入代码修改。

## Phase 1: Contracts and Persistence

- [x] 定义文档预览、预设、预览计划和执行结果的 Rust contracts，以及稳定错误码/错误消息。
- [x] 在 SQLite 初始化中增加 `presets`、`preset_skills`，实现幂等迁移和 repository CRUD。
- [x] 统一 Rust/TypeScript 的 Skill key 规范化规则，拒绝空 key。
- [x] 增加数据库迁移、重复成员、改名、删除成员和旧数据库兼容测试。

## Phase 2: Backend Use Cases

- [x] 增加受限文档读取：只允许 `SKILL.md`/`README.md`，按已登记 Skill 和 Agent root 推导路径，检查普通文件、链接、UTF-8 和大小上限。
- [x] 增加预设 CRUD、预览和应用服务；目标 Agent 由调用方显式传入并在后端校验。
- [x] 复用现有启用、停用、跨 Agent 复制和扫描路径；逐项记录 added/enabled/disabled/skipped/failed。
- [x] 注册 Tauri commands，覆盖 offline、missing source、partial failure 和空目标错误。
- [x] 增加 Rust fmt、单元测试、clippy 所需的实现与测试替身。

## Phase 3: Frontend Integration

- [x] 扩展 `frontend/src/api.ts` DTO 和 wrapper，保持所有 IPC 调用集中在该文件。
- [x] 为 `SkillGroup` 派生去重标签集合，加入多标签和 `Untagged` 筛选；保持搜索、分类和 Agent 筛选可组合。
- [x] 在 SkillCard/详情中显示标签和文档入口；实现 loading、缺失、非文本、过大和失败状态。
- [x] 增加预设选择、创建/重命名/删除、成员编辑、影响预览、确认执行和结果汇总。
- [x] 按侧栏选择传递目标 Agent：单 Agent 为单目标，“全部 Agents”为所有已配置目标；执行期间锁定重复操作。
- [x] 调整响应式样式、键盘焦点、按钮命名和滚动区域，不改变现有主题 token 体系。

## Phase 4: Verification and Handoff

- [x] 运行前端 typecheck/build 和 Rust fmt/core test/core clippy；记录 WSL 无法替代的 Windows-only 验收项。
- [ ] 使用真实 Windows/UNC/WSL UNC 路径验收启停、复制、预设应用和文档读取。
- [x] 验证离线 Agent 保留索引、云同步行为不变、预设成员变更不触碰磁盘。
- [x] 运行 Trellis quality check；修复阻断项后再完成任务和会话收尾。

## Rollback Points

- 预设 schema/CRUD、后端应用、前端交互和文档预览按独立阶段提交，任一阶段失败时可以回退该阶段而不影响现有 Skill 表。
- 应用预设只允许增量启用/停用，不执行删除；单项失败保留结果明细，便于人工恢复。

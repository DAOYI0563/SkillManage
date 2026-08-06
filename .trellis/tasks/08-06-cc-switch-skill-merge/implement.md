# Implement: 把 SkillManage 功能融合进 cc-switch

## Execution Order

阶段 A（自定义 Agent + 离线 + .disabled）与阶段 B（LLM 分析 + WebDAV + 预设）。先建地基（fork 分支、迁移机制、自定义 Agent 数据层），再逐个功能落地，每步有独立验证门。

### Step 0 — 开发环境与分支（前置，一次性）

- [x] 0.1 fork cc-switch 仓库到用户 GitHub，克隆到本地 WSL 持久路径（建议 `~/Dev/cc-switch` 或用户指定）。 （fork 已建，origin 已配置，推送待 fork 完成后）
- [x] 0.2 创建 feature 分支 `feat/skill-manage-merge`（基于 upstream main）。
- [x] 0.3 验证构建：`pnpm install` + `pnpm tauri dev` 在 WSL 冒烟；`cargo test` 基线通过。
- [x] 0.4 读取并记录 cc-switch 关键文件位置：`services/skill.rs` 的安装/同步/备份入口、`database/migration.rs` 迁移模式、`commands/mod.rs` 注册、`src-tauri/capabilities/*`、前端 IPC 封装层、现有 skills 面板结构。
- 验证门：dev 能启动，基线测试绿。

### Step 1 — 数据库迁移与数据层

- [x] 1.1 在 `database/migration.rs` 新增版本迁移：`custom_agents`、`skill_agent_links`、`presets`、`preset_skills` 表 + `skills` 新列（offline、summary_en、summary_zh、tags）。
- [x] 1.2 新增 DAO：`database/dao/custom_agents.rs`、`database/dao/presets.rs`；扩展 `database/dao/skills.rs`（离线标记、分析字段读写）。
- [x] 1.3 Rust 单测：迁移幂等、新表 CRUD、skills 新列读写、skill_agent_links 唯一约束。
- 验证门：`cargo test` 相关测试绿。

### Step 2 — 自定义 Agent 领域服务 + Command

- [x] 2.1 `services/skill_manage/custom_agents.rs`：创建/删除/改名/改路径、路径归一化与存在性检查。
- [x] 2.2 扩展扫描：对自定义 Agent 根目录执行扫描，区分 online/offline；`<root>.disabled` 识别。
- [x] 2.3 `commands/custom_agent.rs`：list/create/delete/update/scan/set_skill_agent_enabled。
- [x] 2.4 `commands/mod.rs` + `lib.rs` invoke_handler 注册；capabilities 权限检查。
- [x] 2.5 前端：`src/hooks/useCustomAgents.ts` + IPC wrapper + 自定义 Agent 管理 UI（现有 skills 面板内）。
- 验证门：cargo clippy/fmt 绿；前端 typecheck；dev 冒烟创建/删除自定义 Agent。

### Step 3 — 离线检测 + .disabled 语义

- [x] 3.1 扫描报告结构（ScanReport）落地：online/offline/disabled/enabled。
- [x] 3.2 离线 Agent 保留索引逻辑 + 恢复可访问时重扫。
- [x] 3.3 `.disabled` 切换：启用 = 移动到 `skills_root/<name>`，停用 = 移动到 `<name>.disabled`（仅自定义 Agent 根目录）。
- [x] 3.4 前端：离线状态展示（badge/文案）、`.disabled` 技能切换按钮。
- 验证门：Rust 测试（离线保留索引、禁用切换不越界）；dev 冒烟。

### Step 4 — LLM 批量分析

- [x] 4.1 定位 cc-switch 现有模型/API 配置读取方式，设计分析配置来源。
- [x] 4.2 `services/skill_manage/analysis.rs`：批量分析、并发控制（默认 4）、超时、错误隔离。
- [x] 4.3 后台任务 + 进度/取消：`AnalysisJob` 状态机，command `analyze_skills`/`get_analysis_job`/`cancel_analysis_job`。
- [x] 4.4 结果写库：summary_en/summary_zh/tags。
- [x] 4.5 前端：分析按钮 + 进度 UI + 取消。
- 验证门：单测（并发、取消、错误隔离）；dev 冒烟用真实模型 key 验证。

### Step 5 — WebDAV 技能同步

- [ ] 5.1 新增 `commands/skill_webdav.rs`：upload/download/preview，远端 namespace `cc-switch/skills/`。 ⏸ 用户决定本期不做，记入后续
- [ ] 5.2 复用现有 webdav 服务 + 全局锁；与配置同步隔离。 ⏸ 用户决定本期不做，记入后续
- [ ] 5.3 前端：备份/恢复/预览 UI（挂在技能面板）。 ⏸ 用户决定本期不做，记入后续
- 验证门：单测（namespace 隔离）；手工冒烟（本地 WebDAV 或假远端）。

### Step 6 — 命名预设

- [x] 6.1 `services/skill_manage/preset.rs`：CRUD + 成员保存（事务替换）+ 规范化 skill_key。
- [x] 6.2 应用预览：`PresetApplyPreview`（to_enable/to_disable/to_copy/skipped/unavailable）。
- [x] 6.3 应用执行：激活/停用增量语义，逐项独立 + 重扫 + 明细结果。
- [x] 6.4 command + 前端预设 UI（选择预设 → 预览 → 确认 → 执行 → 汇总）。
- 验证门：单测（预览计划、部分失败、同名跨 Agent 匹配）；dev 冒烟。

### Step 7 — 回归与收尾

- [x] 7.1 `cargo fmt` + `cargo clippy` 全绿。
- [x] 7.2 `cargo test` 全量绿。
- [x] 7.3 前端 `tsc --noEmit`（cc-switch 用 `pnpm typecheck`）+ `pnpm build`。
- [x] 7.4 WSL dev 冒烟：既有 provider 切换、既有 skills 面板、新功能全部可用。
- [x] 7.5 更新 CHANGELOG 与文档（可选）。
- [x] 7.6 提交 feature 分支 + 推送远端。

## Validation Commands

```bash
# 前端（在 cc-switch 根目录）
pnpm install
pnpm typecheck
pnpm build:renderer

# Rust
cd src-tauri && cargo fmt --check && cargo clippy --all-targets && cargo test

# 冒烟
pnpm tauri dev
```

## Review Gates

- Step 1/2 完成 → 数据层 + 自定义 Agent CRUD 可交付验收。
- Step 3 完成 → 离线/disabled 语义可验收。
- Step 4/5/6 各自完成 → 对应功能可单独验收。
- Step 7 → 全量回归门，通过后进入 check/commit。

## Rollback Points

- 每步独立提交；feature 分支 + 迁移版本号递增保证可回退单个迁移。
- 关键回滚点：Step 1 迁移、Step 3 离线语义、Step 5 WebDAV namespace。任一有问题可单独 revert 对应 commit。
- 未破坏既有 `AppType` 与 SSOT 流程，回退不涉及既有功能改造。

## Open Questions（实现前需确认）

- OQ1: 自定义 Agent 的 skills_root 是用户手填路径还是需要目录选择器？（影响前端交互与 capabilities 权限）
- OQ2: LLM 分析的模型/API key 配置复用 cc-switch 的哪个入口（providers？settings？）——需先定位。
- OQ3: 预设作用域：单个 Agent vs 所有 Agent（参考 SkillManage 已定：侧栏单 Agent 或"全部"）。
- OQ4: WebDAV skills 备份是打包目录上传还是上传索引+文件差异？默认打包单文件（简单可靠）。

# 把 SkillManage 功能融合进 cc-switch

## Goal

在 fork 的 cc-switch 代码库上做二次开发，把 SkillManage（本项目）中有价值且 cc-switch 缺失的 Skill 管理能力融合进 cc-switch 现有的技能管理架构，形成"cc-switch + 增强技能管理"的衍生版本。第一阶段落地自定义 Agent 根目录、离线检测、`.disabled` 扫描（阶段 A），并融合 LLM 批量分析、WebDAV 技能同步、命名预设（阶段 B）。UI 与平台安全存储（阶段 C）后续单独规划。

## Confirmed Facts

### cc-switch (v3.19.1, fork 基座) 现状

- Tauri 2 + Rust + React/TS + Tailwind，pnpm 管理，`src-tauri` 为 Rust 侧。
- 技能管理已是统一架构（v3.10.0+）：SSOT 存 `~/.cc-switch/skills/`，`skills` 表带 `enabled_claude/codex/gemini/grokbuild/opencode/hermes` 应用开关，安装时同步到各应用目录。
- 已有能力：技能仓库（Repo）增删、发现、安装/卸载（含 ZIP）、备份/恢复、更新检查、skills.sh 搜索、`InstalledSkill`/`Skill`/`SkillRepo` 等类型。
- `AppType` 是固定枚举（Claude/ClaudeDesktop/Codex/Gemini/GrokBuild/OpenCode/OpenClaw/Hermes），**没有自定义 Agent / 自定义 skill 根目录**。
- `services/skill.rs`（4728 行）是技能领域主服务；`database/dao/skills.rs` 是 DAO；`database/schema.rs` 负责建表与迁移。
- WebDAV 同步（`commands/webdav_sync.rs` + `services/webdav.rs`）同步的是**数据库配置**，不是 skills 目录。
- 无 `.disabled` 目录扫描、无路径离线检测语义、无 LLM 批量分析、无技能命名预设。

### SkillManage (v0.3) 差异能力（待融合）

1. **自定义 Agent 管理**：可创建自定义 Agent 并为其设置独立 skills 根目录（cc-switch 缺失）。
2. **路径离线检测**：SQLite 索引保留，路径不可访问时显示"路径离线"而非误判删除。
3. **`.disabled` 目录扫描**：同时扫描 `<root>` 与 `<root>.disabled`。
4. **LLM 批量分析**：OpenAI 兼容接口单项/批量分析、并发控制、进度显示与取消，生成双语摘要/标签。
5. **WebDAV 云同步**：针对 skills 数据/目录的云端备份、预览与冲突处理（cc-switch 现仅同步配置）。
6. **命名预设 Presets**：保存/应用技能分组，激活/停用预设成员。
7. **Windows 凭据管理器**：API key 安全存储（平台相关）。
8. **安全删除**：删除前展示精确目录、限制删除范围。

## Candidate Scope

### Approved first slice（阶段 A）

- **自定义 Agent 管理**：扩展 `AppType` 或引入自定义 Agent 表，支持用户新增/删除自定义 Agent 及独立 skills 根目录；技能安装/开关可作用于自定义 Agent。
- **路径离线检测**：扫描时区分"路径不可访问"与"目录不存在"，保留索引并标记离线状态。
- **`.disabled` 目录识别**：扫描 `<root>` 与 `<root>.disabled`，在 UI 区分启用/禁用状态。

### Approved second slice（阶段 B）

- **LLM 批量分析**：复用 cc-switch 现有模型/API 配置体系，为已安装技能生成摘要与标签；支持批量、并发、进度与取消。
- **WebDAV 技能同步**：在现有 WebDAV 服务基础上增加 skills 目录/索引的备份与恢复，含预览与冲突提示（需要与现有"配置同步"并存或明确隔离）。
- **命名预设**：保存技能成员清单，按目标 App/Agent 增量激活/停用，执行前预览影响，执行后汇总结果。

### Deferred（阶段 C / 后续）

- UI 重构：技能卡片双语摘要、标签筛选、安全删除对话框、复制到其他 Agent。
- Windows 凭据管理器 API key 存储。
- 中央库/Marketplace 扩展、项目工作区等（cc-switch 已有 repo 发现，不重复建设）。

## Constraints

- 不复制 SkillManage 代码；只吸收可验证的产品交互与数据契约思路，遵守 cc-switch 现有分层（command → services → database DAO）。
- 保持 cc-switch 现有架构：Tauri 2 + Rust + React/TS，不引入第二套桌面后端或 HTTP fallback。
- 跨层功能必须同步：Rust command 注册、`tauri.conf.json` capabilities、前端调用封装。
- 不破坏 cc-switch 现有技能 SSOT 语义（`~/.cc-switch/skills/`）与四应用/多应用开关；自定义 Agent 作为增量扩展。
- 数据库变更走 cc-switch 现有 `database/migration.rs` 迁移机制。
- 前端 UI 沿用 cc-switch 现有组件/主题/i18n 体系（`src/components/skills/` 现有面板）。

## Draft Acceptance Criteria

- [ ] 自定义 Agent：可创建/删除自定义 Agent 及 skills 根目录；已安装技能可对自定义 Agent 开关。
- [ ] 离线检测：扫描不误删索引；UI 区分"离线"与"缺失"。
- [ ] `.disabled`：`<root>.disabled` 下技能被识别为禁用，可切换启用。
- [ ] LLM 分析：批量分析可并发、显示进度、可取消；结果写入 `skills` 表。
- [ ] WebDAV：skills 备份/恢复可用，与现有配置同步互不干扰。
- [ ] 预设：创建/改名/删成员/激活/停用，激活停用前有影响预览，执行后有逐项结果。
- [ ] 前端 typecheck/build、Rust fmt/clippy/test 通过；WSL 环境跑通 `pnpm tauri dev` 冒烟。
- [ ] 既有 cc-switch 功能（provider 切换、现有 skills 面板、备份恢复）不回归。

## Resolved Scope

用户已批准：阶段 A + 阶段 B 融合；WSL 本地开发；fork cc-switch 新建 feature 分支开发。阶段 C（UI 重构、凭据管理器）留待后续。

## Engineering Defaults

- 开发目录：fork cc-switch 到本地 WSL 持久路径（非 `/tmp`），建独立 feature 分支，保留与上游 main 同步能力。
- 自定义 Agent 优先用独立表 `custom_agents`，不改动现有 `AppType` 枚举语义，避免破坏既有 provider 逻辑。
- 新功能 command 独立命名空间（如 `skill_manage_*` 或按功能 `analyze_skills`/`preset_*`），不覆盖 cc-switch 现有 command。
- 迁移幂等：新表用 `CREATE TABLE IF NOT EXISTS`，走 migration.rs 版本号递增。
- 验证优先级：Rust 单测 → clippy/fmt → 前端 typecheck → WSL dev 冒烟；Windows 真实路径验收后续补验。

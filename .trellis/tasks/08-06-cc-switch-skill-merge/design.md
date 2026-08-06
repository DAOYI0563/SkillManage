# Design: 把 SkillManage 功能融合进 cc-switch

## 1. Design Goals

在不破坏 cc-switch 现有技能 SSOT 架构（`~/.cc-switch/skills/` + `skills` 表 + 多应用开关）的前提下，增量引入 SkillManage 的差异化能力：

1. 支持自定义 Agent 与独立 skills 根目录。
2. 扫描语义升级：离线保留索引 + `.disabled` 识别。
3. LLM 批量分析生成摘要/标签。
4. WebDAV 技能备份/恢复（与现有配置同步隔离）。
5. 命名预设的保存与增量激活/停用。

## 2. Scope and Non-goals

### In scope

- `custom_agents` 表 + CRUD command + 技能对自定义 Agent 的开关。
- 扫描时区分离线/缺失，`.disabled` 目录识别。
- LLM 分析：批量、并发、进度、取消；结果写入 `skills` 表新列。
- WebDAV skills 备份/恢复。
- 预设 CRUD、成员保存、应用预览、激活/停用执行与结果汇总。
- 前端：以上能力的 UI 入口（放在现有 `skills` 面板内或旁路）。

### Out of scope

- 阶段 C：技能卡片双语摘要重构、标签筛选、安全删除对话框、Windows 凭据管理器。
- 中央库/Marketplace 扩展、项目工作区、上游 Git 更新检查（cc-switch 已有 repo 发现/更新检查）。
- 修改现有 `AppType` 枚举语义或 `services/skill.rs` 既有 SSOT 流程（仅以兼容方式扩展）。

## 3. Layered Architecture

### Frontend (src/)

- `src/components/skills/` 现有面板加自定义 Agent 管理、分析按钮、预设 UI。
- `src/hooks/` 新增 `useSkillManage.ts`（或按功能拆 `useCustomAgents.ts` / `useSkillAnalysis.ts` / `usePresets.ts`）。
- `src/lib/api/` 或现有 IPC 封装层新增命令 wrapper。
- i18n 新增中文/英文文案。

### Rust services

- 新增 `services/skill_manage/` 模块（或 `services/custom_agents.rs`、`services/preset.rs`、`services/analysis.rs`），只做领域编排。
- `database/dao/custom_agents.rs`、`database/dao/presets.rs`、扩展 `database/dao/skills.rs`（加分析字段、离线标记）。
- 复用现有 `services/skill.rs` 的安装/同步/备份基础方法。

### Commands

- 新增 `commands/custom_agent.rs`、`commands/preset.rs`、`commands/skill_analysis.rs`；WebDAV 技能同步挂到现有 `webdav_sync.rs` 或新 `commands/skill_webdav.rs`。
- 在 `commands/mod.rs` 注册；`lib.rs` 中 `invoke_handler` 加入。
- `tauri.conf.json` capabilities 增加所需权限（文件系统、dialog 如需）。

## 4. Data Model

### custom_agents

```sql
CREATE TABLE IF NOT EXISTS custom_agents (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL UNIQUE,
  skills_root TEXT NOT NULL,
  created_at INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL DEFAULT 0
);
```

- 技能对自定义 Agent 的开关：`skills` 表已有 per-app 布尔列。新增自定义 Agent 需要一列开关，或引入 `skill_agent_links(skill_id, agent_type, agent_key, enabled)` 关联表。设计决策：若自定义 Agent 数量有限（预期少），用关联表更灵活，避免每次加 Agent 都 ALTER TABLE。

```sql
CREATE TABLE IF NOT EXISTS skill_agent_links (
  skill_id TEXT NOT NULL,
  agent_key TEXT NOT NULL,        -- 自定义 Agent 的 id 字符串或内置 AppType::as_str()
  enabled INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (skill_id, agent_key)
);
```

### skills 表新增列（离线标记 + 分析字段）

```sql
-- migration: ADD COLUMN offline INTEGER NOT NULL DEFAULT 0
-- ADD COLUMN summary_en TEXT, summary_zh TEXT
-- ADD COLUMN tags TEXT  -- JSON array，复用 SkillManage function_tags 思路
```

### presets / preset_skills

```sql
CREATE TABLE IF NOT EXISTS presets (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL UNIQUE,
  created_at INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS preset_skills (
  preset_id INTEGER NOT NULL,
  skill_key TEXT NOT NULL,   -- 规范化技能名（目录名）
  PRIMARY KEY (preset_id, skill_key)
);
```

成员用规范化名称（如目录名），不依赖某个 Agent 的 skill_id，跨 App/Agent 可匹配。

## 5. Contracts

### Custom Agent

```text
list_custom_agents() -> Vec<CustomAgent>
create_custom_agent(name, skills_root) -> CustomAgent
delete_custom_agent(id) -> bool
update_custom_agent(id, name, skills_root) -> CustomAgent
scan_custom_agent(id) -> ScanResult   // 复用/扩展现有扫描
set_skill_agent_enabled(skill_id, agent_key, enabled) -> bool
```

### Offline / .disabled

```text
scan_skills() -> ScanReport { online_agents, offline_agents, disabled_skills, enabled_skills, ... }
```

扫描返回每 Agent 状态：online/offline；离线 Agent 不触发索引删除。

### LLM Analysis

```text
analyze_skills(skill_ids: Vec<String>, refresh: bool) -> AnalysisJob { job_id, total, ... }
get_analysis_job(job_id) -> AnalysisJob { status, processed, succeeded, errors }
cancel_analysis_job(job_id) -> AnalysisJob
```

### Presets

```text
Preset { id, name, skill_keys, created_at, updated_at }
PresetApplyRequest { preset_id, target_agent_keys: Vec<String>, mode: Activate|Deactivate }
PresetApplyPreview { target_count, member_count, to_enable, to_disable, to_copy, skipped, unavailable, warnings }
PresetApplyResult { added, enabled, disabled, skipped, failed, details }
```

### WebDAV skills sync

```text
skill_webdav_upload() -> SyncResult      // 备份 skills 目录/索引到远端
skill_webdav_download() -> SyncResult    // 从远端恢复
skill_webdav_preview() -> DiffPreview    // 变更预览
```

与现有 `webdav_sync_*`（配置同步）在远端路径/namespace 上隔离（如 `skills/` 子目录）。

## 6. Key Semantics

### 自定义 Agent 的 SSOT

SkillManage 的模型是"每个 Agent 独立根目录，SSOT = Agent 目录"。cc-switch 的模型是"SSOT = `~/.cc-switch/skills/`，安装时同步到各 App 目录"。融合语义：**自定义 Agent 的 skills_root 作为该 Agent 的启用目标目录**；从 SSOT 安装/启用技能时同步到 `skills_root`；`.disabled` 采用移动 `skills_root/<name>.disabled` 的 SkillManage 语义还是符号策略需在设计里定稿。默认：启用 = 目录存在于 `skills_root/`；停用 = 移动为 `<name>.disabled`（与 SkillManage 一致，真实移动）。

### 离线检测

每次扫描先探测 `skills_root` 可访问性。不可访问 → 标记 `offline=1`，保留该 Agent 全部索引行；UI 显示"路径离线"。恢复可访问 → 全量重扫对齐索引。不删除任何文件。

### 预设激活/停用（增量，不破坏预设外技能）

- 激活：对每个成员 + 目标 Agent：已有 active 同名 → skip；只有 disabled 同名 → 移动启用；缺失但有 active 来源 → 跨 Agent 复制；无来源/离线 → unavailable。
- 停用：仅对属于预设成员的 active 技能停用；预设外技能不动。
- 批量操作不跨 Agent 原子化；逐项独立执行，部分失败不阻止后续，完成后重扫受影响 Agent，返回逐项明细。

### LLM 分析

- 复用 cc-switch 已有的模型/API 配置入口（需定位现有配置读取方式，如 providers/usage 相关）。
- 并发上限可配置（默认 4）；每项超时与错误隔离；结果只写数据库不写文件。
- 摘要写入 `summary_en/summary_zh`，标签写入 `tags` JSON 数组。

## 7. Migration and Compatibility

- 全部新表走 `database/migration.rs` 版本递增 + `CREATE TABLE IF NOT EXISTS`。
- `skills` 新增列用 `add_column_if_missing` 模式（cc-switch 已有该辅助函数）。
- 不修改现有 `AppType`；内置 App 行为完全不变。
- WebDAV 远端用新 namespace（`cc-switch/skills/`），与现有配置备份共存；下载恢复前先预览差异。
- 旧数据库无新表时对应功能空态可用。

## 8. Risks and Mitigations

| Risk | Mitigation |
| --- | --- |
| 改 `skills` 表影响既有安装流程 | 只加列不动主键/既有列；`add_column_if_missing` 幂等 |
| 自定义 Agent 开关模型（列 vs 关联表）选错 | 用 `skill_agent_links` 关联表，避免反复 ALTER |
| `.disabled` 移动语义与 cc-switch 现有同步流程冲突 | 仅对自定义 Agent 根目录启用该语义；内置 App 流程不动 |
| WebDAV 双同步互踩 | 远端 namespace 隔离 + 下载前预览 + 全局锁 |
| 离线标记误判 | 只对"路径不可访问"置离线；"目录存在但空"不算离线 |
| 大规模 LLM 分析拖垮主线程 | 后台任务 + 进度查询 + 取消，复用 SkillManage jobs 思路 |
| 与上游 cc-switch 同步困难 | 独立 feature 分支，尽量新增文件而非改动既有文件 |

## 9. Verification Targets

- Rust：迁移测试（新表 + 新列）、custom_agents CRUD、离线扫描保留索引、`.disabled` 切换、预设预览/激活/停用部分失败、WebDAV namespace 隔离、analysis job 取消。
- Frontend：typecheck/build；自定义 Agent 创建/删除、离线状态展示、预设流程、分析进度 UI。
- Runtime：WSL 下 `pnpm tauri dev` 冒烟 + 手工验收；既有 skills 面板与 provider 切换不回归。

# 融合 skills-manager 有益功能

## Goal

研究 `xingkongliang/skills-manager` 的产品与实现，选择能提升 Skill 日常管理效率、且不破坏本项目 Windows 路径安全和现有 WebDAV 同步语义的功能，分阶段融合进当前 Tauri/Rust/React 应用。

## Confirmed Facts

### 参考项目提供的能力

- 统一技能库：从 Git、本地目录、`.zip`/`.skill` 或 skills.sh 安装。
- Marketplace/AI 搜索、Skill 标签与 `Untagged` 筛选。
- 命名预设：按预设批量启用/停用技能。
- 全局/项目工作区、Linked Workspace，以及多工具同步。
- Skill 文档预览、来源检查、上游更新追踪。
- Git 备份、快照恢复、活动日志和日志导出。

### 本项目当前边界

- 前端入口与主要用例编排在 `frontend/src/main.tsx`，Tauri IPC 唯一入口是 `frontend/src/api.ts`。
- Rust 当前以 Agent 根目录为数据源，SQLite `skills` 记录 `agent_id/path/status` 和 AI 分析字段；没有中央库、预设、项目工作区或上游来源字段。
- 已有 Agent 发现、目录扫描、Skill 分组、详情对话框、Agent 间复制/启停、批量操作、AI 分析和 WebDAV 云同步。
- 文件操作通过 Windows 路径安全边界执行；离线路径保留索引，删除和移动必须继续拒绝链接越界。
- 直接照搬中央库、Marketplace、项目工作区或 Git 备份会引入新的存储模型和迁移风险，不作为默认第一期范围。

## Candidate Scope

### Approved first slice

- **来源预览**：在现有详情对话框内读取已登记 Skill 的 `SKILL.md`/README 文档，限制读取范围和大小，并清晰处理缺失、不可读和非文本文件。
- **标签筛选**：复用现有 AI `function_tags`，增加标签筛选、`Untagged` 筛选和卡片上的标签提示；不在第一期引入另一套标签事实来源。
- **命名预设**：保存 Skill 分组并针对选定 Agent 批量应用，复用现有启停/复制安全路径；预设操作必须可预览影响范围，并避免隐式删除源目录。

### Deferred unless explicitly expanded

- 中央技能库与 Git/本地/压缩包安装器。
- skills.sh/SkillsMP Marketplace 和联网 AI 搜索。
- 项目工作区、Linked Workspace、symlink/copy 模式选择。
- 上游 Git 更新检查、源代码 diff、Git 备份/恢复和活动日志导出。

## Constraints

- 不复制参考项目代码；只吸收可验证的产品交互和数据契约思路。
- 保持当前 Tauri 2 + Rust + React/TypeScript 架构，不引入第二套桌面后端或 HTTP fallback。
- 跨层功能必须同步 Rust contract、command 注册、`frontend/src/api.ts` 和调用者。
- 轻量的只读预览/筛选可以先落地；涉及数据库迁移和批量文件写入的预设必须先完成设计、回滚语义和测试。

## Draft Acceptance Criteria

- [x] 选定的参考功能在当前 Agent 根目录模型下有明确的用户价值和边界。
- [x] 来源预览、标签筛选、预设（若纳入）均不绕过现有路径安全与 pending/busy 保护。
- [x] UI 能区分加载、空数据、离线、缺失文档和失败状态，并支持键盘/窄屏使用。
- [ ] 相关前端 typecheck/build、Rust fmt/clippy/test 和 Windows 真实路径验收完成；WSL 已完成前端、fmt、core harness test/clippy，Windows MSVC/UNC 需在 Windows 环境补验。

## Resolved Scope

用户已批准第一期采用 **来源预览 + 标签筛选 + 命名预设**。中央库、Marketplace、项目工作区、Git 备份和上游更新检查留作后续阶段。

## Resolved Preset Semantics

预设的应用范围和写入语义采用推荐方案：侧栏选中单个 Agent 时只作用于该 Agent，选中“全部 Agents”时作用于所有已配置 Agent；激活只新增/启用预设成员，停用只停用预设成员，不影响预设之外的 Skill，也不删除源目录；执行前展示新增、启用、跳过和失败数量。这样可以复用当前 `SkillGroup`/复制/启停路径，并避免“切换预设”带来的意外破坏。若改为精确替换当前 Agent 全部 Skill，状态更一致但误操作风险明显更高。

## Engineering Defaults

- 预设成员按现有 `SkillGroup` 的稳定规范化名称保存，而不是保存某个 Agent 上的数据库 ID；同名 Skill 可跨 Agent 匹配。
- 预设的新增、改名、删成员只修改 SQLite 中的成员清单；只有明确点击激活/停用时才执行文件系统操作。
- 批量应用不做跨文件系统事务；每个 Agent/Skill 独立执行，返回成功、跳过和失败明细，失败时保留已完成操作并触发重新扫描。
- 来源预览只接受后端枚举的 `SKILL.md` 或 `README.md` 文件名，不接受前端传入任意路径；读取有大小、文本格式和链接安全限制。
- 标签筛选以现有 `function_tags` 为唯一事实来源；`function_category` 负责单一主领域，`function_tags` 负责不重复主领域的细粒度能力/技术/对象/场景。筛选规则支持多选标签和 `Untagged`，不在第一期引入手工标签写入。

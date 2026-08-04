# Design: 融合 skills-manager 有益功能

## 1. Design Goals

在不引入中央技能库和第二套同步模型的前提下，把参考项目中最能改善日常管理效率的三项能力落到当前 Agent 根目录模型：

1. 从已登记的 Skill 安全读取来源文档。
2. 用已有 AI 标签快速缩小 Skill 列表。
3. 保存命名预设，并按当前 Agent 作用域增量应用。

现有 Agent 目录仍是唯一文件事实来源，SQLite 只保存索引、分析结果和预设成员关系。

## 2. Scope and Non-goals

### In scope

- `SKILL.md`/`README.md` 只读预览。
- 标签筛选、`Untagged` 筛选、卡片标签提示。
- 预设的列表、创建、重命名、删除、成员保存。
- 预设应用预览，以及激活/停用执行结果汇总。
- 现有启停、跨 Agent 复制、扫描、忙碌状态和路径安全机制的复用。

### Out of scope

- 中央库、Marketplace、skills.sh、Git/压缩包安装。
- 项目工作区、Linked Workspace、symlink/copy 策略选择。
- 上游 Git 更新检查、源码 diff、Git 备份恢复、活动日志导出。

## 3. Layered Architecture

### Frontend

- `frontend/src/main.tsx` 继续持有列表、筛选、选中 Agent、批处理和 busy 状态。
- `frontend/src/skill-groups.ts` 在现有分组结果上派生去重后的标签集合，并给 `SkillGroup` 增加 `tags`。
- `frontend/src/api.ts` 增加文档和预设 DTO、IPC wrapper；组件不直接调用 Tauri。
- 现有详情对话框增加文档文件选择和受限正文区域。
- 预设 UI 放在现有工具栏/批量操作区域附近：预设成员编辑只改变保存的清单，激活/停用先请求预览再确认执行。

### Rust application/domain

- 增加预设应用服务，负责把预设成员、目标 Agent 和当前扫描索引转换为逐项操作计划；Tauri command 只做参数校验、调用服务和返回契约。
- 预设应用服务调用现有 `SkillEngine`/文件系统路径安全方法完成启用、停用和重新扫描，不在 command 中直接复制、移动或删除目录。
- 增加文档读取服务方法：根据 `skill_id` 从数据库取得已登记路径和所属 Agent，后端推导允许的文档路径后读取；前端不能提交任意本地路径。

### Persistence

新增两张 SQLite 表，不修改现有 `skills` 行的语义：

```sql
presets(
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL UNIQUE,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
)

preset_skills(
  preset_id INTEGER NOT NULL,
  skill_key TEXT NOT NULL,
  PRIMARY KEY (preset_id, skill_key)
)
```

成员表用规范化 Skill 名称作为 `skill_key`。保存时拒绝空名称；不依赖某个 Agent 的 `skills.id`，因此同名 Skill 能在多个 Agent 间匹配。Repository 用事务显式替换成员清单，避免依赖连接级外键开关。

## 4. Contracts

### Document preview

```text
get_skill_document(skill_id: i64, filename: SkillDocumentName)
  -> SkillDocument { filename, content, size_bytes }
```

`SkillDocumentName` 只允许 `SKILL.md`、`README.md`。后端约束：

- 从数据库记录和 Agent root 推导路径，不信任前端路径。
- Skill 必须是已登记的直接子目录，Agent root 必须与当前索引一致。
- 文档文件必须是普通文件，拒绝符号链接/联接点和越界路径。
- 读取上限为 256 KiB；超过上限返回 `document_too_large`，不静默读取完整大文件，也不把失败伪装成截断成功。
- 非 UTF-8、缺失、离线和无权限都映射为稳定错误码，UI 显示可理解的状态。

### Presets

```text
Preset { id, name, skill_keys, created_at, updated_at }

PresetApplyRequest {
  preset_id,
  target_agent_ids: Vec<i64>,
  mode: Activate | Deactivate
}

PresetApplyPreview {
  target_count,
  member_count,
  to_enable,
  to_disable,
  to_copy,
  skipped,
  unavailable,
  warnings
}

PresetApplyResult {
  added,
  enabled,
  disabled,
  skipped,
  failed,
  details
}
```

建议保持 command 数量小而明确：预设 CRUD/成员保存、应用预览、应用执行；应用执行必须重新读取当前索引，不把前端预览结果当作授权或事实。目标 Agent 由前端依据侧栏状态显式传入：单 Agent 传一个 ID，“全部 Agents”传当前配置的所有 ID，空目标直接拒绝。

## 5. Preset Semantics

### Activate

对每个预设成员和目标 Agent：

1. 已有 active 同名 Skill：跳过。
2. 只有 disabled 同名 Skill：通过现有启用路径移动并标记 enabled。
3. 目标 Agent 缺少该 Skill，但其他已索引 Agent 有 active 来源：通过现有跨 Agent 复制路径新增。
4. 没有可用来源或路径离线：记录 unavailable/failed，不删除任何目录。

### Deactivate

只对目标 Agent 中属于预设成员的 active Skill 执行现有停用路径；预设外 Skill 保持不变，缺失成员只计入 skipped。

### Partial failures

文件操作不能跨 Agent 原子回滚。每项操作独立执行，失败不会阻止后续安全项；完成后重新扫描受影响 Agent，返回逐项结果。UI 必须明确显示“部分完成”，不能只显示成功 toast。

## 6. UI Behavior

- 分类是 Skill 的单一高层主领域，继续用于页面分组和单选筛选；标签是 0-6 个细粒度能力/技术/对象/场景标签，位于现有搜索/分类筛选附近并支持多选。`Untagged` 只显示没有任何有效 `function_tags` 的分组，标签不重复分类名称或分类中的宽泛词。
- Skill 卡片显示有限数量标签，过多标签用数量提示；标签文本不能改变卡片高度布局。
- 详情中按 Agent 行提供 `SKILL.md`/`README.md` 预览入口，避免同名 Skill 在不同 Agent 上路径不明确。
- 预设编辑器使用当前已过滤/选中的 Skill 分组作为成员候选，保存前校验名称和至少一个成员。
- 激活/停用流程为“选择预设 -> 预览影响 -> 明确确认 -> 执行 -> 汇总结果”。执行期间复用现有 busy/pending 保护，禁止重复提交。
- 窄屏下筛选和预设控件允许换行；正文预览使用固定最大高度和滚动，不撑破详情对话框。
- 加载、空列表、离线、缺失文档、失败和部分成功都使用现有消息/错误样式，不新增第二套通知系统。

## 7. Migration and Compatibility

- 数据库初始化通过 `CREATE TABLE IF NOT EXISTS` 增加预设表；现有 `skills` 数据和旧数据库备份逻辑保持不变。
- 新表不存在时预设列表为空，升级不改变现有 Agent 状态。
- 预设只保存关系，不会在启动、扫描或云同步时隐式写入 Agent 目录。
- WebDAV 云同步第一期不上传预设表，避免改变现有同步协议；预设属于本机配置，后续若需要同步必须单独设计版本和冲突策略。

## 8. Risks and Mitigations

| Risk | Mitigation |
| --- | --- |
| 同名 Skill 内容来自不同来源 | 预设只按现有分组名匹配；预览和结果明细显示实际来源 Agent/path。 |
| 预览后目录状态发生变化 | 执行时后端重新计算；结果以执行时状态为准。 |
| 批量操作部分失败 | 每项结果可追踪，执行后重扫，不做静默吞错。 |
| 文档读取越界或读取链接 | 只允许后端枚举文件名、数据库路径和普通文件检查。 |
| 标签为空或 JSON 损坏 | 复用现有解析规则，归入无标签，不影响列表加载。 |
| 迁移破坏已有数据库 | 新表独立、幂等初始化，并增加旧库迁移/CRUD 测试。 |

## 9. Verification Targets

- Rust: 数据库迁移、预设成员事务、规范化 key、预览计划、激活/停用部分失败、文档路径边界和大小限制测试。
- Frontend: 标签筛选组合、Untagged、预设目标 Agent 选择、预览确认、失败汇总和文档缺失状态的 typecheck/build 验证。
- Runtime: Windows 真实路径（含 disabled root、UNC/WSL UNC 和离线 Agent）验收；窄屏详情/筛选交互验收。

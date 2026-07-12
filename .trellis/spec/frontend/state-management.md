# 前端状态管理

## 状态模型

SkillManage 当前不使用全局状态库。根 `App` 维护跨页面/组件的应用状态，Dialog 等叶组件维护局部草稿，纯派生结果通过 `useMemo` 计算。

### 1. Rust 返回的源状态

- `agents: Agent[]`
- `skills: Skill[]`
- `llmConfig: LlmConfig | null`
- `analysisJob: AnalyzeJob | null`

这些值来自 `frontend/src/api.ts`，不是浏览器本地缓存。mutation 后优先重新调用 `loadAgents()` / `loadSkills()`，让 Rust/SQLite/文件系统结果成为事实来源。

### 2. 视图与交互状态

- 搜索、分类和当前 Agent：`searchQuery`、`categoryFilter`、`selectedAgentId`。
- 批量选择：`selectedKeys: Set<string>`，key 来自 `SkillGroup.key`。
- 表单：新增 Agent 字段和 LLM 配置草稿。
- UI 状态：`settingsOpen`、`loading`、`busy`、`message`、`error`。

这些状态不写入 Rust，除非用户触发明确的保存 command。

### 3. 派生状态

`selectedAgent`、`filteredSkills`、`skillGroups`、`categories`、`visibleGroups`、`selectedGroups` 和 active 计数都由源状态推导。参考 `frontend/src/main.tsx` 与 `frontend/src/skill-groups.ts`。

不得为这些值建立第二套 `useState`。

## 选择状态

选择以规范化后的 Skill 名称 key 为单位，而不是单个数据库 ID。`groupSkills()` 将多个 Agent 中的同名 Skill 聚为一个 `SkillGroup`。

- 更新 `Set` 时复制新实例。
- 刷新 Skills 后，根据新的 `groupSkills(nextSkills)` 清理失效 key。
- 切换 Agent 时清空选择，避免对不可见集合执行批量操作。
- “选择当前结果”只影响 `visibleGroups`，不隐式选择被筛掉的数据。

如果改变 `SkillGroup.key` 规则，必须检查选择、批量操作和 React `key` 的全部消费者。

## `loading`、`busy` 与反馈

- `loading`：通用加载、表单提交或刷新状态，由 `run()` 管理。
- `busy`：同步全部、批量分析、批量状态切换、批量删除等长操作。
- 控件禁用通常使用 `loading || busy`，防止写操作重入。
- `message` 与 `error` 是全局可见反馈；新操作开始时先清理旧反馈。
- Dialog 内部可保留与单个保存动作相关的局部错误。

新增异步流程应使用 `try/finally` 保证两个 pending 标志恢复，不依赖成功路径手工复位。

## 数据刷新与一致性

- 新增 Agent：创建 -> 同步该 Agent -> 重载 Agents/Skills。
- 同步全部：逐 Agent 同步 -> 重载 Agents/Skills -> 用 `summarizeUniqueSkills()` 生成摘要。
- Skill 状态、复制、删除：Rust 操作成功 -> 重载受影响集合。
- 更新 Agent 路径：更新路径 -> 同步新路径 -> 并行重载 Agents/Skills。
- 路径离线是有效状态；不得把空扫描结果当作删除全部索引。UI 使用 `SyncResult.offline` 和 `Agent.availability` 呈现。

不要在前端猜测文件系统最终状态，也不要只局部修改一个 Skill 后跳过 Rust 返回值和后续刷新。

## 批量操作

- 当前批量操作显式迭代 `SkillGroup.items`，保证每个 Agent 的物理目录都被处理。
- 运行期间设置 `busy`，禁用重复提交。
- 破坏性批次先展开精确路径并确认。
- 新的批量 API 必须保留 requested/succeeded/failed/errors 等逐项或汇总结果，不能用单一 boolean 掩盖部分成功。
- 后台分析以 `AnalyzeJob` 为状态机；UI 只在终态结束轮询或订阅。

## 何时引入更大的状态抽象

目前没有引入 Redux/Zustand 的证据。只有在出现多个页面、跨窗口共享或难以由领域 hook 管理的状态时才评估外部状态库。

在此之前，优先顺序是：

1. 纯函数派生。
2. 叶组件局部 state。
3. 领域 hook。
4. 最后才是全局 store。

## 常见错误

- 原地修改 `Set` 或数组，导致 React 不重渲染。
- 在 mutation 后手工拼 DTO，遗漏 `availability`、分析字段或新 contract 字段。
- 把 `offline` 等价为“数据不存在”。
- 在多个 handler 重复实现同一分组/统计逻辑。
- 将所有新功能继续堆进 `main.tsx`，使状态所有权无法判断。

# Hooks 与副作用规范

## 当前事实

当前前端只使用 React 内建 `useState`、`useMemo`、`useEffect`，没有自定义 hooks、React Query 或外部状态库。主要例子位于 `frontend/src/main.tsx`，局部表单同步例子位于 `frontend/src/components/SystemSettingsDialog.tsx`。

不要在规范或新代码中假设一个不存在的 `hooks/` 框架。只有出现清晰、可命名的领域状态机时才建立它。

## `useState`

- 只存储源状态或用户正在编辑的草稿。
- 应用级源状态包括 `agents`、`skills`、`llmConfig`、`analysisJob`。
- 视图状态包括 `searchQuery`、`categoryFilter`、`selectedAgentId`、`selectedKeys`、dialog 开关。
- 组件局部状态包括设置对话框的 `drafts`、`savingId`、`saveError`。
- 更新 `Set`、`Map` 或对象时创建新实例，不原地修改。参考 `toggleSelect()`。

## `useMemo`

只用于可由现有 state/props 推导、且需要稳定重算边界的数据：

- Agent 过滤后的 Skills。
- `groupSkills()` 聚合结果。
- 分类集合、可见分组和选中分组。
- 每个 Agent 的 active Skill 计数。

不要把派生值再放入 `useState` 并用 effect 同步；这会制造第二份事实来源。简单的一次属性读取也不需要 `useMemo`。

## `useEffect`

effect 仅用于与 React 外部系统同步：

- 初始加载调用 `run(bootstrap)`。
- Agents 变化后修正失效的 `selectedAgentId`。
- 注册 document click listener，并在 cleanup 中移除。
- Dialog 打开或 Agents 变化时重建局部路径草稿。

规则：

- effect 本身不声明为 `async`；在 effect 内调用具名异步函数。
- 依赖数组包含 effect 读取的响应式值。
- 订阅、DOM listener 和 Tauri event listener 必须返回 cleanup。
- 使用 `api.onAnalyzeProgress()` 时保存并调用其 `UnlistenFn`；不得留下窗口生命周期之外的订阅。
- 不用 effect 代替明确的用户事件处理器。

## 数据加载与 mutations

当前模式是：

1. handler 调用 `frontend/src/api.ts` 的具名方法。
2. `run()` 统一清理/设置 `loading`、`message`、`error`。
3. mutation 成功后重新读取受影响的 Agents/Skills，避免手工拼接不完整 DTO。
4. 长批次额外使用 `busy`，并展示 `analysisJob` 进度。

初始化时可用 `Promise.all()` 并行读取互不依赖的配置、Agents 与 Skills；存在顺序或文件系统副作用的批量写操作保持显式顺序。

## 何时抽取自定义 Hook

满足以下多项时，才创建 `src/hooks/use<Domain>.ts`：

- 一个领域拥有 3 个以上相互关联的 state。
- 同一组异步 handlers、effect/订阅和状态转移需要一起维护。
- 根 `App` 只需要消费稳定输入/输出，而不应知道内部轮询或取消细节。
- 逻辑能以 Agent、Skill、AnalysisJob 等领域名称清楚描述。

候选边界是分析任务、Agents 数据和 Skills 选择，而不是泛化的 `useApi()` 或 `useAsync()`。抽取时仍通过 `api.ts` 访问 Tauri。

## 异步安全

- pending 状态在 `finally` 中恢复；不要让异常使 `busy` 永久为 true。
- 轮询必须识别终态：当前 `AnalyzeJob` 使用 `completed`、`completed_with_errors`、`cancelled`。
- 组件卸载后仍可能完成的订阅/轮询应支持取消或忽略过期结果。
- 不发起无界并发。前端批次与 Rust `Semaphore` 的并发限制是两层不同控制，不能互相替代。

## 禁止模式

- 在多个组件各自调用 `invoke()` 并复制 loading/error 逻辑。
- 用 effect 维护 `skillGroups`、`categories` 等纯派生 state。
- 缺少 cleanup 的 document/Tauri listener。
- 创建与领域无关、只包一行 `useState` 的 hook。
- 通过空依赖数组隐藏实际依赖或使用 lint 忽略规避 stale closure。

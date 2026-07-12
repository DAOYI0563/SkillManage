# 前端质量规范

## 必须保持的模式

### 单一 IPC 边界

`frontend/src/api.ts` 是唯一 `invoke/listen` 入口。评审时运行：

```bash
rg -n "@tauri-apps/api|\binvoke\(|\blisten\(" frontend/src
```

除 `api.ts` 外出现结果即需要解释或修正。

### 明确的异步反馈

- 操作开始时清理旧 `message` / `error`。
- 操作期间设置 `loading` 或 `busy` 并禁用重复提交。
- 使用 `finally` 恢复 pending 状态。
- 失败转换为可见错误，不静默吞掉。
- 批量与后台任务展示 total/completed/succeeded/failed 或等价逐项结果。

### 破坏性操作

- Skill 删除确认必须展示实际目录，明确不可恢复。
- Agent 删除只移除配置，不删除源目录，文案必须明确区分。
- 叶组件只上抛删除意图；业务容器负责路径展开和确认。
- 前端确认不能替代 Rust 的管理边界、`.system` 和链接安全检查。

### 可访问交互

- 原生控件优先。
- 自定义可点击容器提供键盘和 ARIA 行为。
- focus-visible 样式不得被移除。
- 图标按钮有可访问名称。
- disabled 状态同时反映真实 pending/不可用条件。

## 当前质量门禁

```bash
npm --prefix frontend run typecheck
npm --prefix frontend run build
```

根目录的 `npm run check` 还会执行前端 typecheck/build 与 Rust fmt。Windows 整体验证见 `scripts/check-rust-windows.cmd` 和 `README.md`。

当前仓库没有前端自动化测试框架。这是现状，不应在报告中声称存在组件测试。修改纯聚合、选择或状态逻辑时，至少完成 typecheck、production build 和针对受影响流程的 Tauri/Windows 手工验证；若任务引入测试框架，必须在 `frontend/package.json` 提供稳定命令并为关键逻辑补回归测试。

## 评审检查表

- [ ] 没有在 `api.ts` 之外新增 Tauri import 或 command 字符串。
- [ ] Rust DTO、command 参数、状态字符串和前端类型保持同步。
- [ ] 新状态有明确所有者，没有把派生数据复制进 `useState`。
- [ ] effect 依赖完整，listener/subscription 有 cleanup。
- [ ] 写操作 pending 时不能重复提交。
- [ ] 离线路径仍显示 offline，不被解释为已删除。
- [ ] 批量操作处理部分成功、取消和错误。
- [ ] 嵌套按钮不会意外触发卡片选择。
- [ ] 新 CSS 复用 token、类名语义清楚、键盘 focus 可见。
- [ ] typecheck 和 build 通过。

## 禁止模式

- 组件直接操作文件、DB、Credential Manager 或 LLM。
- 在 UI 中写本地 HTTP/FastAPI fallback；新版运行时没有该路径。
- 复制 `groupSkills()`、Agent 图标或 command error 解析逻辑。
- 用全局 mutable 对象保存 React 状态。
- 用 `alert`/日志代替页面错误反馈，或记录 API key/完整 prompt/私人 Skill 内容。
- 删除确认只显示数量，不显示实际路径。
- 为规避类型错误使用 `any` 或宽泛断言。

## 已知热点不是范例

- `frontend/src/main.tsx` 当前承担较多状态与 handler；新独立功能应抽取清晰边界，不能继续无上限增长。
- 当前源码中“添加 Agent”提交按钮存在重复渲染。它是需在相关任务触碰时清理的意外重复，不是 UI 模式。
- `AnalyzeJob` 当前既支持 API 暴露的 event listener，也在 `main.tsx` 使用轮询。新增流程应选择一个清晰生命周期并保持同一 contract，不复制第三套状态来源。

## 完成定义

前端修改只有在以下条件同时满足时才可报告完成：类型检查通过、production build 通过、跨层 command/DTO 已核对、受影响的 Windows/Tauri 用户流程得到验证，并且没有扩大上述已知热点。

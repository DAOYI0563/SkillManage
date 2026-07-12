# 前端开发规范

本目录描述 SkillManage 当前 React/TypeScript 前端的真实结构。运行时是 Tauri WebView，不存在浏览器 HTTP/FastAPI 后端；所有桌面能力都经 `frontend/src/api.ts` 调用 Rust command。

## 当前技术边界

- React 19 + TypeScript strict + Vite，依赖见 `frontend/package.json`。
- 应用入口和主要用例编排位于 `frontend/src/main.tsx`。
- 唯一 Tauri `invoke/listen` 入口是 `frontend/src/api.ts`。
- 纯 Skill 聚合与展示模型位于 `frontend/src/skill-groups.ts`。
- 可复用 UI 位于 `frontend/src/components/`；样式集中在 `frontend/src/styles.css`。
- 当前没有 React Query、Redux、Zustand、CSS Modules、Tailwind 或前端测试框架。

## 规范索引

| 文档 | 何时阅读 |
|---|---|
| [目录结构](./directory-structure.md) | 新增、移动前端文件或决定职责归属时 |
| [组件规范](./component-guidelines.md) | 新建或修改 React 组件、props、交互和样式时 |
| [Hooks 规范](./hook-guidelines.md) | 增加 effect、订阅、异步流程或抽取自定义 hook 时 |
| [状态管理](./state-management.md) | 修改 Agents、Skills、选择、筛选、任务或表单状态时 |
| [类型安全](./type-safety.md) | 修改 DTO、IPC 参数、状态字符串或错误处理时 |
| [质量规范](./quality-guidelines.md) | 开发完成、自查或评审前 |

## Pre-Development Checklist

开始前端修改前：

- [ ] 阅读 [目录结构](./directory-structure.md)、[类型安全](./type-safety.md) 和 [质量规范](./quality-guidelines.md)。
- [ ] 涉及组件时阅读 [组件规范](./component-guidelines.md)。
- [ ] 涉及状态、effect、后台任务时阅读 [Hooks 规范](./hook-guidelines.md) 与 [状态管理](./state-management.md)。
- [ ] 涉及 Tauri command、DTO、错误或事件时同时阅读 [跨层 IPC 规范](../cross-layer/index.md)。
- [ ] 搜索 `frontend/src/api.ts`、Rust command 和现有调用者，确认没有重复定义边界。

## Quality Check

完成前端修改后：

- [ ] 阅读并逐项执行 [质量规范](./quality-guidelines.md) 的评审检查表。
- [ ] 重新核对 [类型安全](./type-safety.md)；若涉及 IPC，同时核对 [跨层 IPC 规范](../cross-layer/index.md)。
- [ ] 运行 `npm --prefix frontend run typecheck` 和 `npm --prefix frontend run build`。
- [ ] 搜索 `@tauri-apps/api`、command 名和状态字符串，确认唯一边界与前后端一致。
- [ ] 在真实 Tauri/Windows 流程中验证受影响的交互、offline 和破坏性操作语义。

## 不可破坏的不变量

1. 组件不得直接导入 `@tauri-apps/api`；唯一例外是 `frontend/src/api.ts`。
2. UI 不直接读写文件、SQLite、凭据或 LLM；这些行为由 Rust 负责。
3. Rust DTO 字段、空值和状态字符串发生变化时，必须同步 `frontend/src/api.ts`。
4. 破坏性操作必须展示精确影响范围，并在 pending 期间禁用重复提交。
5. `legacy/python/` 只用于迁移对照，不是新前端代码的接口或结构依据。

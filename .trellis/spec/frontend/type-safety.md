# TypeScript 与 IPC 类型安全

## 编译器基线

`frontend/tsconfig.json` 启用 `strict: true`、`isolatedModules: true`、`noEmit: true` 和 Bundler module resolution。所有前端改动必须通过：

```bash
npm --prefix frontend run typecheck
npm --prefix frontend run build
```

不要通过关闭 strict、扩大 `skipLibCheck` 范围或加入全局声明来绕过真实类型错误。

## DTO 所有权

前端 IPC DTO 集中在 `frontend/src/api.ts`：`Agent`、`Skill`、`LlmConfig`、`LlmConfigUpdate`、`AnalyzeAgentResult`、`AnalyzeJob`、`SyncResult`。

- 字段名镜像 `src-tauri/src/contracts/mod.rs` 的 serde 输出，保持 snake_case。
- Rust `Option<T>` 在前端表示为 `T | null`；只有序列化时确实可能缺失的字段才用 `?`。
- 当前 `LlmConfig.api_key?: string | null` 是兼容性较宽的既有定义；Rust 实际会序列化该字段为字符串或 `null`。新字段不要复制这种 optional 放宽，触碰该 contract 时应收紧并核对调用者。
- 数据库 ID 使用 `number`，时间戳使用 ISO 字符串，不在组件内重新解释为其他形态。
- 不在组件旁复制一个“更方便”的 Agent/Skill interface。

contract 变化必须同步 Rust、`api.ts` 和所有消费者。详见 `../cross-layer/ipc-data-flow.md`。

## 状态字符串

稳定集合使用联合字面量：

```ts
status: 'active' | 'inactive'
availability: 'online' | 'offline'
```

`AnalyzeJob.status` 当前保留 `| string` 作为兼容逃生口，因为 Rust contract 仍以 `String` 表示。新增稳定 job 状态时，必须同时更新 Rust 状态转移、前端终态判断和 UI 文案；不要在其他 DTO 普遍复制 `| string`。

## Command 参数映射

Rust command 参数使用 snake_case 标识符，Tauri JavaScript 调用使用 camelCase key。映射只出现在 `api.ts`：

```ts
updateAgentPath: (id, skillsPath) =>
  command<Agent>('update_agent_path', { agentId: id, skillsPath })
```

- UI 调用具名方法，不直接拼 command 名或参数对象。
- DTO payload（如 `LlmConfigUpdate`）按 contract 原样传递；单独参数显式映射为 Tauri 所需名称。
- 参数改名时搜索 Rust command、`api.ts` 和调用者，不能只改一端。

## 错误边界

`command<T>()` 是把 Tauri rejection 从 `unknown` 归一化为 JavaScript `Error` 的唯一位置。当前 Rust 错误载荷是 `{ code, message }`，前端 UI 主要展示 `message`。

- 仅允许在该边界做受控类型收窄；组件使用 `error instanceof Error ? error.message : String(error)`。
- 不在组件匹配 Rust debug 字符串或中文 message 来决定业务分支。
- 如果未来需要按 `code` 分支，应扩展一个具名 typed error 并在 `command<T>()` 保留 code，而不是在消费者重新 cast。
- API key、完整 prompt 或私人 Skill 内容不得进入错误对象或日志。

## Props 与局部类型

- 单组件 props 使用文件内 `type Props`。
- 领域展示模型与其纯转换同文件，例如 `SkillGroup` 位于 `skill-groups.ts`。
- 只用于一个函数的参数对象可内联；跨调用边界或包含多个字段时使用具名类型。
- 回调参数使用领域对象而非松散的 `Record<string, unknown>`。

## 运行时验证

当前前端没有 Zod 等运行时 schema；Tauri IPC 被视为受控内部边界，外部 LLM JSON 的校验和清洗在 Rust `infra/llm.rs` 完成。

只有新增真正不受信任的浏览器输入或外部数据源时才引入运行时验证，并把验证放在数据进入边界，而不是每个组件各自验证同一 payload。

## 禁止模式

- `any`、无依据的 `as SomeType` 或在多个消费者重复 cast 同一 payload。
- 用可选字段掩盖 Rust/TS contract 不一致。
- 在组件中定义 command 字符串和返回类型。
- 通过 message 文本判断 `offline`、`conflict` 等错误类别。
- 对 DOM 使用无检查的非空断言；当前 `document.getElementById('root')!` 仅适用于由 `index.html` 保证存在的根节点。

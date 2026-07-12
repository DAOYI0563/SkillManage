# 跨层契约规范

本目录负责 React、Tauri command、Rust contract、SQLite/文件系统以及后台事件之间的共同约束。任何一端的局部修改都可能造成运行时 IPC 失败或状态语义漂移。

## 规范索引

| 文档 | 内容 |
|---|---|
| [IPC 数据流](./ipc-data-flow.md) | command 注册、参数/DTO、错误、事件、状态字符串和变更检查表 |

相关规范：

- [前端规范](../frontend/index.md)
- [Rust / Tauri 规范](../rust-tauri/index.md)
- [通用跨层思考指南](../guides/cross-layer-thinking-guide.md)

## Pre-Development Checklist

涉及 IPC、DTO、command、事件、配置字段或状态值时：

- [ ] 阅读 [IPC 数据流](./ipc-data-flow.md)。
- [ ] 从用户操作一路追踪到 Rust/存储，再追踪返回/事件到 UI。
- [ ] 搜索 command 名、字段名和状态字符串的所有消费者。
- [ ] 明确输入验证在哪一层、错误以什么 code/message 返回。
- [ ] 同步 Rust contract、handler 注册、前端 API wrapper 和调用者。
- [ ] 验证 null、空集合、offline、部分成功、取消和错误分支。

## Quality Check

完成跨层修改后：

- [ ] 按 [IPC 数据流](./ipc-data-flow.md) 的变更流程从 UI 追踪到存储，再追踪返回和事件。
- [ ] 核对 command 函数、`generate_handler!`、`frontend/src/api.ts` wrapper 与调用者。
- [ ] 核对 DTO 字段、nullability、参数 key、错误 code/message 和状态字符串。
- [ ] 运行 Rust 相关测试、前端 typecheck/build，并验证 offline、取消、部分成功和破坏性操作。
- [ ] 确认没有组件私有 payload、文本错误分支或 HTTP/FastAPI fallback。

## 核心原则

一个 payload 只有一个所有者：Rust contract 定义传输形状，`frontend/src/api.ts` 定义 TypeScript 镜像和调用方式。组件、SQL、文件适配器不得各自发明私有版本。

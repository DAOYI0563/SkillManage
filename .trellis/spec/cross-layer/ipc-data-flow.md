# React ↔ Tauri ↔ Rust IPC 数据流

## 端到端路径

```text
用户事件
  -> React handler (`frontend/src/main.tsx` / component callback)
  -> typed API (`frontend/src/api.ts`)
  -> Tauri invoke/listen
  -> command (`src-tauri/src/commands/mod.rs`)
  -> AppState dependency (`src-tauri/src/lib.rs`)
  -> application / repository / filesystem / config / LLM
  -> serde DTO 或 AppErrorPayload
  -> api.ts error/type boundary
  -> React source state -> useMemo 派生 -> 组件
```

UI 不跨过 command 直接理解 SQL schema、物理目录移动、Credential Manager 或 LLM HTTP 响应。

## Command 对照

| 前端 API | Tauri command | Rust 返回 |
|---|---|---|
| `api.llmConfig()` | `get_llm_config` | `LlmConfig` |
| `api.updateLlmConfig()` | `update_llm_config` | `LlmConfig` |
| `api.webdavConfig()` | `get_webdav_config` | `WebDavConfig`（不含密码） |
| `api.testWebDavConnection()` | `test_webdav_connection` | `WebDavConnectionResult`（不保存草稿） |
| `api.updateWebDavConfig()` | `update_webdav_config` | `WebDavConfig`（不含密码） |
| `api.clearWebDavConfig()` | `clear_webdav_config` | `()` |
| `api.previewCloudSync()` | `preview_cloud_sync` | `CloudSyncPreview` |
| `api.applyCloudSync()` | `apply_cloud_sync` | `CloudSyncResult` |
| `api.agents()` | `list_agents` | `Vec<Agent>` |
| `api.addAgent()` | `create_agent` | `Agent` |
| `api.deleteAgent()` | `delete_agent` | `()` |
| `api.updateAgentPath()` | `update_agent_path` | `Agent` |
| `api.syncAgent()` | `sync_agent` | `SyncResult` |
| `api.analyzeAgent()` | `analyze_agent` | `AnalyzeResult` |
| `api.startAnalyzeAgentJob()` | `start_analyze_agent_job` | `AnalyzeJob` |
| `api.analyzeJob()` | `get_analyze_job` | `AnalyzeJob` |
| `api.cancelAnalyzeJob()` | `cancel_analyze_job` | `AnalyzeJob` |
| `api.allSkills()` / `api.skills()` | `list_skills` | `Vec<Skill>` |
| `api.analyzeSkill()` | `analyze_skill` | `Skill` |
| `api.setSkillStatus()` | `set_skill_status` | `Skill` |
| `api.enableSkillForAgent()` | `enable_skill_for_agent` | `Skill` |
| `api.deleteSkill()` | `delete_skill` | `DeleteResult` |
| `api.openPath()` | `open_path` | `()` |

Rust command 还必须出现在 `src-tauri/src/lib.rs::generate_handler![]`。表中任一行变化时核对四处：command 函数、handler 注册、`api.ts` wrapper、调用者。

### 云同步预览与执行

- 读取 WebDAV 配置只能返回 endpoint、username、configured；password 只在更新/测试的输入 payload 中短暂出现，不能回到 DTO、错误或日志。
- preview_cloud_sync 只读取两端状态并生成短时 preview id；React 必须展示每项上传、下载、删除、跳过和冲突，取消或关闭预览不能执行写入。
- apply_cloud_sync 接收 previewId 与每项 CloudSyncConflictResolution。前端参数键是 previewId，Rust 参数名是 preview_id；所有冲突未选择时 UI 禁止提交。
- 预览过期、远端 ETag 变化或本机同步版本变化（key、state、content hash、status、target、online/protected 状态）返回 cloud_preview_stale；单次重采集的 `changed_at`/`deleted_at` 差异不属于版本变化。调用者按稳定错误 code 提示重新预览，不能重试旧 id 或按中文错误文本分支。
- CloudSyncResult 的 partial_failure 和 warnings 是正常的部分成功事实来源；成功或部分成功后重新读取 Agents 与 Skills，不在 UI 手工猜测文件系统结果。

## 命名与序列化

### DTO 字段

- Rust serde contract 和 TypeScript DTO 都使用 snake_case：`agent_id`、`skills_path`、`last_synced_at`、`function_summary_zh`。
- Rust `Option<T>` 对应前端 `T | null`。
- `LlmConfig.api_key` 当前在 TypeScript 中额外标为 optional，是既有兼容例外；Rust contract 仍输出该 key。新增字段不得用 optional 掩盖 contract 漂移。
- `PathAvailability` 序列化为 `online/offline`。
- `Skill.status` 是 `active/inactive`；旧数据库 `missing/deleted/trashed` 在 Rust migration 处理，不暴露成正常 UI 状态。

### Command 参数

Rust 参数是 snake_case，JavaScript invoke key 使用 camelCase：

| Rust | 前端 invoke key |
|---|---|
| `agent_id` | `agentId` |
| `skill_id` | `skillId` |
| `skills_path` | `skillsPath` |
| `source_skill_id` | `sourceSkillId` |
| `target_agent_id` | `targetAgentId` |
| `job_id` | `jobId` |

该映射只由 `frontend/src/api.ts` 持有；组件不拼参数对象。

## 错误路径

Rust `AppError` 序列化为 `{ code, message }`。`frontend/src/api.ts::command<T>()` 当前将 rejection 归一化为 JavaScript `Error`，主要保留 `message` 供 UI 展示。

- UI 不按中文 message 或 debug 字符串判断业务类别。
- 若新 UI 需要对 `offline`、`conflict` 等 code 分支，先让 API boundary 保留 typed code，再由调用者使用。
- `SyncResult.offline`、`Agent.availability` 等正常业务状态优先使用 DTO 字段，不应依赖异常文本。
- 错误和日志不得包含 API key、完整 prompt 或私人 Skill 内容。

## 后台事件

事件名固定为 `analysis-progress`，payload 是与查询接口相同的 `AnalyzeJob`：

```text
JobManager update
  -> app.emit("analysis-progress", AnalyzeJob)
  -> api.onAnalyzeProgress(handler)
  -> React job state
```

`main.tsx` 当前使用 `get_analyze_job` 轮询，而 `api.ts` 也暴露 listener。两条路径必须共享同一字段、状态和终态判断：

- `queued`
- `running`
- `cancelling`
- `cancelled`
- `completed`
- `completed_with_errors`

新增状态时同步 Rust 状态机、contract、前端类型、轮询终态、event 消费和 UI 文案。订阅路径必须在 effect cleanup 中调用 `UnlistenFn`。

## 关键业务语义

### Offline

文件路径不可访问不是删除：Rust 保留索引并返回 `offline: true`；前端显示离线并保留 Skill。

### Agent 路径更新

更新路径会清理该 Agent 的旧数据库索引并同步新路径，但不会移动或删除旧目录文件。前端确认/提示必须保持该语义。

### Skill 删除

前端展示精确路径并确认；Rust 仍必须验证直接子目录、`.system`、`SKILL.md` 和 symlink/junction 边界。任何一层都不能假设另一层确认后即可跳过自身责任。

### 批量分析

`AnalyzeJob` 的 total/completed/succeeded/failed/errors 是端到端状态。UI 不用本地计数替换 Rust job 事实来源。

## Contract 变更流程

1. 搜索字段/command/status 的所有定义和消费者。
2. 先明确 Rust contract、nullability、状态集合和错误类别。
3. 更新 service/repository 产生的数据。
4. 更新 command 签名与 `generate_handler!`。
5. 更新 `frontend/src/api.ts` 类型、参数和返回泛型。
6. 更新 React state、派生逻辑和组件。
7. 增加/更新 Rust 测试；运行前端 typecheck/build。
8. 对 offline、空值、错误、部分成功和取消做端到端验证。

## Scenario：新增或修改 Tauri command

### 1. Scope / Trigger

当 command 名、参数、返回 DTO、错误类别或前端调用方式发生变化时使用本场景。即使只增加一个字段，也会同时影响 Rust handler、注册表、TypeScript 类型和 UI 消费者。

### 2. Signatures

以现有路径更新 command 为基准：

```rust
#[tauri::command]
pub fn update_agent_path(
    state: State<'_, AppState>,
    agent_id: i64,
    skills_path: String,
) -> AppResult<Agent>
```

```ts
updateAgentPath: (id: number, skillsPath: string) =>
  command<Agent>('update_agent_path', { agentId: id, skillsPath })
```

### 3. Contracts

- command 名：Rust/注册表使用 `update_agent_path`。
- 请求：`agentId: number`、`skillsPath: string`；路径由 Rust 统一 trim、展开和拒绝 `..`。
- 响应：完整 `Agent`，包含 `availability`、`skill_count` 和 nullable `last_synced_at`。
- 后续同步：更新路径与扫描是两个明确 command；UI 保存后调用 `sync_agent`。
- 错误：统一 `{ code, message }`，不返回 rusqlite/IO debug payload。

### 4. Validation & Error Matrix

| 条件 | 负责层 | 结果 |
|---|---|---|
| 路径为空或包含 `..` | `WindowsFileSystem.normalize_input()` | `invalid_input` |
| Agent 不存在 | repository | `not_found` |
| 新路径已被其他 Agent 使用 | repository transaction | `conflict` |
| 路径保存成功但当前不可访问 | `sync_agent` | 正常 `SyncResult { offline: true }`，不是异常 |
| SQLite/文件读取失败 | infra -> `AppError` | 稳定 `database_error` / `io_error` |

### 5. Good / Base / Bad Cases

- **Good**：保存在线 UNC/WSL UNC 路径，清理旧索引、扫描新目录并刷新 UI。
- **Base**：提交与当前路径大小写等价的值，返回当前 Agent，不移动文件。
- **Bad**：路径含 `..`、重复绑定或 DB 失败；不产生半完成索引，不删除旧目录。

### 6. Tests Required

- Rust：`updating_agent_path_clears_only_the_old_index`，断言旧文件仍存在、旧索引清空、新路径可重新同步。
- Rust：路径 normalize 测试覆盖盘符与 WSL UNC，并断言 `..` 被拒绝。
- 跨层：静态核对 command、handler 注册、TS wrapper 的名称和参数 key。
- 前端：typecheck/build；Tauri 冒烟验证 online/offline 两种提示。

### 7. Wrong vs Correct

#### Wrong

```tsx
// 组件私自拼 command，并把失败文本当作 offline
await invoke('update_agent_path', { agent_id: id, path })
```

#### Correct

```tsx
await api.updateAgentPath(agent.id, path)
const result = await api.syncAgent(agent.id)
if (result.offline) {
  // 作为稳定业务状态展示，不解析错误字符串
}
```

## 静态核对

```bash
rg -n "#\[tauri::command\]|generate_handler" src-tauri/src
rg -n "command<|@tauri-apps/api|analysis-progress" frontend/src
rg -n "active|inactive|queued|running|cancelling|cancelled|completed_with_errors|completed" frontend/src src-tauri/src
```

静态数量相同不是充分条件；还要核对命令名、参数 key、返回 DTO 与实际调用者。

## 禁止模式

- 组件直接 `invoke()` 或本地定义 Rust DTO 的私有变体。
- command 返回数据库 row、内部 enum debug 值或 reqwest response。
- 前后端分别维护不同的 job 状态集合。
- 根据错误 message 猜测 code。
- 用 HTTP/FastAPI fallback 绕过 Tauri；新版没有本地 HTTP runtime。
- 只改 contract 一端并依赖 TypeScript optional 字段“兼容”。

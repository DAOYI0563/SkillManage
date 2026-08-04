# Contracts、Tauri Commands 与错误

## IPC Contracts

`src-tauri/src/contracts/mod.rs` 是 Rust 端 IPC DTO 的所有者。当前核心 contract：

- `Agent` / `PathAvailability`
- `Skill`
- `SkillDocument` / `SkillDocumentName`
- `Preset` / `PresetPayload` / `PresetApplyRequest`
- `PresetApplyPreview` / `PresetApplyResult` / `PresetAction`
- `SyncResult` / `DeleteResult`
- `LlmConfig` / `LlmConfigUpdate`
- `AnalyzeResult` / `AnalyzeJob`
- `AppErrorPayload`

规则：

- 跨层结构 derive `Serialize`；接受前端 payload 的结构 derive `Deserialize`。
- DTO 只包含可序列化、稳定、UI 真正需要的字段。
- Rust 字段名保持 snake_case，前端类型逐字段镜像。
- Rust `Option<T>` 序列化为 `null`；不得让前端用 optional 随意掩盖空值契约。
- 枚举通过 serde 明确字符串形式。`PathAvailability` 使用 `#[serde(rename_all = "snake_case")]` 输出 `online/offline`。
- `active`、`inactive`、job status 等字符串属于兼容契约；改名需要迁移和跨层同步。

不要把 rusqlite `Row`、reqwest `Response`、`PathBuf` 或内部锁直接暴露给 IPC。

## 稳定错误

`src-tauri/src/error.rs` 用 `thiserror` 定义内部错误，并序列化为：

```json
{ "code": "offline", "message": "路径当前不可访问: ..." }
```

当前稳定 code：

| Variant | code |
|---|---|
| `InvalidInput` | `invalid_input` |
| `NotFound` | `not_found` |
| `Conflict` | `conflict` |
| `Offline` | `offline` |
| `Io` | `io_error` |
| `DocumentTooLarge` | `document_too_large` |
| `Database` | `database_error` |
| `Json` | `json_error` |
| `Llm` | `llm_error` |
| `Credential` | `credential_error` |
| `Internal` | `internal_error` |

新增错误类别时：

1. 添加明确 variant 和稳定 code。
2. 确保 message 对用户安全，不包含 API key、完整 prompt、私人 Skill 内容或 debug backtrace。
3. 检查前端 `command<T>()` 是否需要保留该 code 做业务分支。
4. 为重要映射增加序列化/command 测试。

不得把 `format!("{error:?}")` 或任意内部错误原样作为 IPC contract。

## Command 结构

简单读取 command 可以直接调用已封装 repository/config：

```rust
#[tauri::command]
pub fn list_agents(state: State<'_, AppState>) -> AppResult<Vec<Agent>> {
    state.repo.list_agents()
}
```

阻塞文件系统或 SQLite 组合操作从 async command 进入 `spawn_blocking`：

```rust
#[tauri::command]
pub async fn sync_agent(
    state: State<'_, AppState>,
    agent_id: i64,
) -> AppResult<SyncResult> {
    let engine = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || engine.sync_agent(agent_id))
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?
}
```

真正异步的 reqwest/Tokio service 直接 `.await`，不套阻塞线程。参考 `analyze_skill()`。

Command 允许：

- 读取 `State<'_, AppState>` 或 `AppHandle`。
- 将字符串路径交给 `WindowsFileSystem.normalize_input()`。
- 补充默认参数、检查配置是否完成。
- 调用一个明确 service/use case 并映射 join error。

Command 不允许：

- 写 SQL、遍历目录、解析 YAML/LLM JSON。
- 持有无界后台循环或全局 mutable registry。
- 复制 application/service 中的状态转移。
- 返回不稳定 debug 字符串。

`analyze_agent()` 当前包含轮询 job 终态的兼容入口；新 command 不应继续把长用例编排堆入 `commands/mod.rs`。

## Command 注册

每个可调用 command 必须同时存在于：

1. `src-tauri/src/commands/mod.rs` 的 `#[tauri::command]` 函数。
2. `src-tauri/src/lib.rs` 的 `tauri::generate_handler![...]`。
3. `frontend/src/api.ts` 的 typed wrapper。
4. 至少一个前端调用者或明确保留的兼容入口。

修改时使用 `rg` 搜索 command 名，核对没有注册缺失、孤儿 wrapper 或旧参数。

### Skill 文档与预设命令

- `get_skill_document(skill_id, filename)` 只接受 `SKILL.md`/`README.md` 的枚举值。Rust 根据数据库中的 Skill 路径和 Agent root 推导文件位置；前端不得提交任意路径。
- `SkillDocument` 只返回 `filename`、`content`、`size_bytes`。读取上限为 256 KiB，超限返回稳定 `document_too_large`，不在 contract 中伪装成截断成功。
- `list_presets`、`create_preset`、`update_preset`、`delete_preset` 只读写 `presets`/`preset_skills`，不执行文件系统操作。名称和成员 key 在 repository 边界规范化，空值返回 `invalid_input`，重名返回 `conflict`。
- `preview_preset_apply` 与 `apply_preset` 都接收 `PresetApplyRequest`，目标 Agent 必须由调用者显式传入且非空。执行服务重新读取当前索引，不把前端预览 DTO 当作执行授权；每项失败留在 `actions` 中并继续处理其他项。
- 激活预设只 copy/enable 预设成员，停用只 disable 预设成员；不删除预设之外的 Skill。离线 Agent 返回 warning/unavailable 并保留索引。

## 参数命名

- Rust 函数参数使用 snake_case，如 `agent_id`、`skills_path`。
- 前端 invoke 参数使用 Tauri 的 camelCase key，如 `agentId`、`skillsPath`。
- 结构化 payload 可使用一个 serde DTO，例如 `payload: LlmConfigUpdate`。
- 入口负责 trim/normalize 的原始字符串，不把未校验路径传到 SQL 或文件操作。

## `AppState` 可见性

只有 command/装配层应知道 Tauri `State<'_>`。内部 service 接收拥有/clone 的依赖或 port，不接收 `State`，这样逻辑可以在无 Tauri runtime 的测试中运行。

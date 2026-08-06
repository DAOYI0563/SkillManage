# 配置、LLM 与后台任务

## 配置与密钥分离

`src-tauri/src/infra/config.rs` 将非敏感设置和 API key 分开：

- `settings.json`：`base_url`、`model`、`timeout`、`concurrency`。
- Windows Credential Manager：service `SkillManage`、account `llm-api-key`。
- 旧 `%LOCALAPPDATA%/SkillManage/.env`：仅在新 settings 尚不存在时一次性导入。

规则：

- API key 不写入 SQLite、settings JSON、日志、错误或二进制测试 fixture。
- 保存时 trim base URL/model/key；base URL 去尾 `/`。
- timeout 最低 1 秒；concurrency clamp 为 1..=32。
- `include_secret` 只有设置表单明确需要回填时才为 true。
- 非 Windows 的环境变量 secret 分支只服务开发/测试兼容，不是产品存储方案。

新增配置字段时为旧文件提供 serde default，并同步 Rust contract、前端表单与兼容导入。

## Scenario：WebDAV 云同步配置与凭据

### 1. Scope / Trigger

当新增或修改 WebDAV 地址、用户名、密码存储、连通性校验，或云同步的 HTTPS transport 时使用。本流程跨越 ConfigStore、Credential Manager、WebDAV adapter、Tauri command 和 React 设置表单。

### 2. Signatures

    pub fn load_webdav(&self) -> AppResult<WebDavConfig>;
    pub fn save_webdav(&self, update: WebDavConfigUpdate) -> AppResult<WebDavConfig>;
    pub fn clear_webdav(&self) -> AppResult<()>;
    pub async fn test_webdav_connection(&self, update: WebDavConfigUpdate)
        -> AppResult<WebDavConnectionResult>;

IPC 入口固定为 get_webdav_config、test_webdav_connection、update_webdav_config 与 clear_webdav_config；结构化 payload 使用 WebDavConfigUpdate，不要把密码拆成组件私有 command 参数。

### 3. Contracts

- settings.json.webdav 只保存 endpoint、username；password 只保存到 Windows Credential Manager 的 SkillManage / webdav-password，读取 WebDavConfig 永远不返回密码。
- 旧 settings 文件缺少 webdav 时必须借助 serde default 正常读取；首次保存要求非空密码，已保存配置的空密码表示保留旧密钥。
- 地址必须为无内嵌凭据、无 query/fragment、带主机名的 https URL。用户地址是父目录，transport 只能在其下加入 SkillManage/。
- reqwest 必须保持 default-features = false，使用 rustls-tls-native-roots。这保留 Rustls 且读取系统信任根；禁止 native-tls、自定义危险证书验证器或跟随可能泄露 Basic Auth 的重定向。
- 如果平台适配器的结构在 cfg(windows) 与测试/非 Windows 分支不同，构造也必须隔离在平台工厂中，而不是在通用调用点依赖某个分支的 Default：

    #[cfg(windows)]
    fn default_secret_store() -> Arc<dyn SecretStore> {
        Arc::new(CredentialStore)
    }

### 4. Validation & Error Matrix

| 条件 | 负责层 | 结果 |
|---|---|---|
| HTTP、空主机、URL 内嵌用户信息或 query/fragment | validate_webdav_input | invalid_input，不写配置 |
| 首次保存未提供密码 | ConfigStore::save_webdav | invalid_input，不写 settings 或凭据 |
| 测试连接未提供密码 | CloudSyncService | invalid_input，不保存草稿 |
| Credential Manager 失败 | SecretStore | credential_error，不在日志回显密钥 |
| 401 / 403、远端不可达、协议异常 | WebDAV adapter | cloud_authentication_failed / cloud_unavailable / cloud_protocol_error |

### 5. Good / Base / Bad Cases

- **Good**：用户保存 https 父目录和应用专用密码；应用仅创建 <parent>/SkillManage/，配置读取只返回地址和用户名。
- **Base**：编辑已配置地址或用户名时密码留空；旧密码保持不变，测试连接若需要重新验证则要求用户显式输入。
- **Bad**：用户填入 HTTP、含内嵌凭据的 HTTPS 地址、自签名证书或无权限目录；操作返回安全错误，不写入云端同级文件，也不泄露 Authorization。

### 6. Tests Required

- infra::config：旧默认配置、密码不落入 settings.json、空密码保留旧密钥、清除配置、HTTP/嵌入凭据拒绝。
- infra::webdav：URL 仅落在 SkillManage/ 子目录，ETag/XML 和 history href 不可越界。
- Windows 质量门禁：scripts/check-rust-windows.cmd；依赖变更后用 cargo tree -e features -p reqwest@0.12.28 确认存在 rustls-native-certs 且没有启用 native-tls。

### 7. Wrong vs Correct

#### Wrong

    credential: Arc::new(CredentialStore::default())

这会在 Windows 的 unit struct 适配器上触发 Clippy，并把平台形状的隐式假设泄漏到通用配置层。

#### Correct

    credential: default_secret_store()

把 cfg 分支保留在 adapter 构造边界，使 Windows Credential Manager 与测试内存密钥存储能够独立演进。

## Scenario：云同步预览中的不可归档 Skill

### 1. Scope / Trigger

当本机扫描已确认 Agent 在线、Skill 位于管理边界内，但 `package_skill()` 因归档安全限制或读取失败而无法生成内容哈希时使用。该失败只能保护该 Skill，不能放弃同一 Agent 的其他可同步项，也不能把缺少归档的项误判为本机删除。

### 2. Signatures

```rust
pub fn plan_sync_with_protected_keys(
    baseline: &CloudSyncManifest,
    current_present: &[CloudSyncEntry],
    remote: &CloudSyncManifest,
    online_agents: &BTreeSet<String>,
    protected_keys: &BTreeMap<CloudSyncKey, String>,
    now: &str,
) -> AppResult<CloudSyncPlan>;

pub fn same_entry_versions(left: &[CloudSyncEntry], right: &[CloudSyncEntry]) -> bool;
```

`LocalSnapshot` 内部维护 `protected_keys`；`collect_local_snapshot_with_archiver()` 在测试中允许注入归档函数，生产入口仍使用 `package_skill()`。`same_snapshot()` 必须比较该集合，避免预览期间保护状态变化后执行旧预览；entry 集合则调用 `same_entry_versions()`，按 `CloudSyncKey` 及 `state`、`content_hash`、`status` 比较，不把重新采集产生的 `changed_at` 或历史展示字段 `deleted_at` 当作版本变化。

### 3. Contracts

- `protected_keys` 仅存在于本次 application/domain 规划中；不得写入 WebDAV manifest、SQLite 同步基线或新增 IPC DTO。
- 单个 Agent 的 entries、paths 与 protected keys 必须先保存在 Agent 局部集合中；只有管理边界、目录名唯一性等 Agent 级校验全部完成后才能一起合并到 `LocalSnapshot`。若后续校验要求整 Agent 跳过，三类局部数据必须全部丢弃。
- 每个 protected key 必须并入规划 key 集合，并优先产生既有 `CloudSyncOperation::Skip`；UI 复用 `reason` 展示目录名和安全说明。
- 物化本机 tombstone 前必须排除 protected key。Skip 不得上传、下载、删除、覆盖或修改该 key 的云端清单条目。
- `CloudArchiveUnsafe` 映射到固定的“未通过安全归档检查”说明；其他错误映射到固定的“无法安全读取”说明。不得把路径、原始 I/O 文本、Skill 内容或 debug 字符串带到预览。
- 压缩包上限为 128 MiB；归档生成、WebDAV 上传前校验、下载响应的 `Content-Length` 校验和下载后的实际字节校验必须共享 `skill_archive::MAX_ARCHIVE_BYTES`，不得在 transport 层复制独立上限。未压缩内容上限仍为 256 MiB，文件数上限仍为 10,000，链接、路径穿越和非普通文件限制不变。
- `changed_at` 是本次本机快照采集元数据，不能单独导致 `cloud_preview_stale`；内容哈希、状态、key、Agent target、在线状态或 protected key/reason 变化仍必须使旧预览失效，远端则继续以 ETag 保护。

### 4. Validation & Error Matrix

| 条件 | 负责层 | 结果 |
|---|---|---|
| 单项 `CloudArchiveUnsafe` | snapshot collector | 插入 protected key，生成逐项 Skip；同 Agent 继续收集 |
| 单项 I/O 或其他归档错误 | snapshot collector | 插入 protected key，使用无路径的通用读取原因 |
| Agent 根离线、扫描失败、管理边界异常或 active/inactive 重名 | Agent collector | 保持既有整 Agent 跳过语义，不将其标记为 online |
| 已暂存 protected key 后才发现 Agent 级异常 | Agent collector | 丢弃该 Agent 的 entries、paths、protected keys 与 target，不向全局快照泄漏逐项状态 |
| protected key 存在 baseline 但不在当前归档条目中 | domain planner | 不生成 tombstone、Delete、Download 或 conflict，只生成 Skip |
| protected map/key/reason 在预览后变化 | apply precondition | 返回 `cloud_preview_stale`，要求重新预览 |
| 本机仅重新采集导致 `changed_at`/`deleted_at` 不同 | apply precondition | 视为相同同步版本，允许执行当前预览 |
| 本机 key、内容哈希、状态、Agent target 或在线状态变化 | apply precondition | 返回 `cloud_preview_stale`，要求重新预览 |

### 5. Good / Base / Bad Cases

- **Good**：同一 Codex Agent 有一个超限 Skill 和一个可归档 Skill；预览显示前者 Skip、后者正常 Upload/Download，执行只处理后者。
- **Base**：内容未变但 preview/apply 之间发生新的快照采集；仅 `changed_at` 不同，执行仍继续。
- **Bad**：仅把 `package_skill()` 失败改为 `continue`。缺失条目会被三方同步的 tombstone 物化，可能删除或覆盖仍然存在但无法安全读取的 Skill。

### 6. Tests Required

- domain：protected key 有 baseline/remote 条目时只产生 Skip，`local` 不变为 tombstone，且没有 conflict。
- application：一个 Agent 中一项归档失败时保留其他可同步条目；Skip 原因不包含测试路径或原始错误；保护原因变化使 snapshot 不相等；仅 `changed_at` 不同仍相等，而内容哈希或状态变化使其不相等；若暂存 protected key 后发现 active/inactive 重名，断言整 Agent 的 entries、paths、protected keys、online、target 与目录名均未合并。
- application integration：篡改 pending preview 的 `changed_at` 后 `apply()` 仍完成上传；远端 ETag 变化仍返回 `cloud_preview_stale`。
- archive / transport：恰好 128 MiB 允许，超过 128 MiB 拒绝；WebDAV transport 还须验证旧 64 MiB 以上的对象可通过共享上限。256 MiB 内容、10,000 文件和安全解包回归继续通过。
- Windows：运行 `scripts/check-rust-windows.cmd`；跨层展示仍运行前端 typecheck/build。

### 7. Wrong vs Correct

#### Wrong

```rust
let archive = match package_skill(&path) {
    Ok(archive) => archive,
    Err(_) => continue,
};
```

这会使规划层把在线 Agent 中缺失的 baseline 条目视为删除。

#### Correct

```rust
match package_skill(&path) {
    Ok(archive) => {
        agent_entries.push(CloudSyncEntry::present(
            &agent.name,
            directory_name,
            &archive.content_hash,
            status,
            &now,
        ));
    }
    Err(error) => {
        agent_protected_keys.insert(key, package_skip_reason(&error).into());
        continue;
    }
}
```

Agent 全部校验通过后再把 `agent_protected_keys` 合并到 snapshot；随后 planner 先把 protected key 转成 `CloudSyncOperation::Skip`，再处理普通三方同步规则。这样后置的 Agent 级失败不会泄漏已经暂存的逐项状态。

## LLM 分析流程

`src-tauri/src/infra/llm.rs::LlmService::analyze_skill()` 的当前顺序：

1. 从 repository 读取 Skill。
2. 读取 `SKILL.md`，最多取 12,000 个字符。
3. 加载配置和 Credential Manager secret。
4. 用 `chat_url()` 兼容 base URL、`/v1` 和完整 `/chat/completions`。
5. 发送 OpenAI-compatible Chat Completions 请求。
6. 若服务明确不支持 `response_format`，移除该字段重试一次。
7. 解析 `choices[0].message.content`，提取严格或包裹式 JSON。
8. 限制中文/英文摘要、分类和标签长度。
9. 通过 repository 写回分析结果和时间。

网络、清洗、持久化错误使用 `AppError::Llm`、`Json` 或底层稳定类别；响应正文对外最多截断，不返回凭据。

## 分类与标签边界

`function_category` 和 `function_tags` 来自同一次 LLM 分析，但不是同一种字段：

- `function_category` 是唯一的高层主领域，只能使用 `CATEGORIES` 中的一个规范值；模型返回未知值时归入 `其他`，不能把任意新分类扩散到 UI 分组。
- `function_tags` 是 0-6 个细粒度能力、技术、对象或使用场景标签，存储为 JSON 数组。adapter 负责 trim、限长、去空、大小写不敏感去重，并过滤与规范分类相同或被分类完整包含的宽泛词。
- Prompt 必须明确分类和标签的职责差异，并允许没有合适标签时返回空数组；不能要求模型为了满足数量而重复分类。
- 前端可以用分类组织页面、用标签多选筛选；两者共享同一个分析结果，但不共享同一个筛选语义。

这套清洗必须位于 `infra/llm.rs` 的唯一 adapter 边界，不能让 React 或 SQLite repository 各自实现第二套分类/标签规则。

相关纯函数测试至少断言：未知分类回退为 `其他`、分类重复标签被移除、标签重复被去重，以及 Prompt 包含职责边界。

## Prompt 与隐私

- Prompt/分类常量由 LLM adapter 单点拥有，不复制到 command/UI。
- 日志不得输出 API key、Authorization header、完整 prompt、完整响应或私人 Skill 内容。
- 默认测试不得访问真实网络。
- 真实 LLM 测试必须同时满足 `#[cfg(windows)]` 和显式环境变量开关，参考 `analyzes_real_fixture_when_explicitly_enabled`。

## 真实世界 LLM 兼容（融合 cc-switch 的经验）

把分析能力融合进 cc-switch（fork 二次开发）时，用真实 provider（longcat 中转的 Anthropic 端点）冒烟暴露了几条通用教训，本项目阶段 C 复用分析时同样适用：

- **模型名需要清理上下文扩展后缀**：provider 配置里的模型可能是 `LongCat-2.0[1M]`，其中 `[1M]` 是 Claude Code 上下文扩展标记，Messages API 不接受（HTTP 400 `Unsupported model`）。分析请求前把 `[` 之后截断。`ANTHROPIC_MODEL` 等字段可能带此类后缀。
- **双协议探测**：Anthropic 原生端点走 `/v1/messages`（Messages API，必须带 `anthropic-version: 2023-06-01` 头）；OpenAI 兼容端点走 `/chat/completions`。判定规则：Claude app + base_url 不含 openrouter/githubcopilot → Anthropic。`base_url` 已含完整端点时不得再拼后缀（防 `.../v1/messages/v1/messages`）。
- **响应含 `thinking` block**：推理模型（LongCat/Claude）响应 content 是 `thinking` + `text` 混合块数组，且可能把全部 `max_tokens` 花在 thinking 上。解析要跳过 `type=="thinking"` 找 `type=="text"`；全无 text 时拼接 thinking 文本再提取 JSON；`max_tokens` 建议 ≥1024 给推理留空间。
- **`response_format` 不可盲信**：既有规则已要求"服务不支持则移除重试"，双协议下 Anthropic 端点本来就不支持 OpenAI 的 `response_format`，直接不用。
- **按 directory 反查 id 再写库**：分析入口拿到的是技能目录名，而 `skills.id` 是 `owner/repo:directory` 或 `local:<name>`，直接 `UPDATE ... WHERE id=目录名` 是 0 行空操作且不报错。写回结果必须用 `LOWER(directory)` 匹配。
- **真实冒烟**：真实 LLM 测试保持 `#[ignore]` + 显式开关，用本机已配置的 provider 验证端到端（凭据读取→模型解析→协议选择→解析输出），不放进默认测试集。

## JobManager 状态机

`src-tauri/src/application/jobs.rs` 使用：

- `Arc<RwLock<HashMap<String, AnalyzeJob>>>` 保存可查询 job 快照。
- `CancellationToken` 保存取消能力。
- `Semaphore` 将并发限制在 1..=32。
- `JoinSet` 收集每个 Skill 的完成、失败或取消结果。
- `AppHandle.emit("analysis-progress", job)` 发出 typed 进度事件。

主要状态转移：

```text
queued -> running -> completed
                  -> completed_with_errors
                  -> cancelling -> cancelled
```

所有状态变化都更新 `updated_at`；终态设置 `finished_at`；任务结束后移除 cancellation token。

## 并发与取消规则

- 禁止无界 `spawn`、无界队列或直接按 Skill 数量同时发请求。
- 获取 semaphore permit 后才能启动单项分析。
- 调度新 item 前检查 cancellation；task 内再次检查，减少取消竞态。
- 取消是协作式状态，必须保留已经成功/失败的统计。
- join error、业务错误和取消应分别计数/记录，不能全部折叠成一个字符串。
- Tauri 退出或未来增加长期持久 job 时，需要明确清理/恢复策略。

## 事件与查询

Rust event 和 `get_analyze_job` 返回同一个 `AnalyzeJob` contract。前端当前既提供 `api.onAnalyzeProgress()`，也在 `main.tsx` 轮询：

- 修改字段或状态时两条消费路径必须同时兼容。
- 不创建只存在于 event、查询接口没有的第二种 job payload。
- 新 UI 流程应选择清晰的订阅或轮询生命周期，订阅必须调用 `UnlistenFn` cleanup。

## 现存热点

- `JobManager::start()` 当前直接接收 `SqliteRepository`、`LlmService` 和 Tauri `AppHandle`。这是可运行的迁移结果，但替换成本较高。新增另一种 LLM、持久 job 或非 Tauri event sink 时，应先提取分析 port/event sink，而不是继续增加具体 infra 参数。
- 当前取消分支通过比较 `AppError` 的格式化字符串识别 `cancelled`。新状态机不得复制文本匹配；触碰该逻辑时应改为明确的 typed cancellation 结果。
- 已完成 job 当前仍保留在 `jobs` map 中。若应用支持长期运行或大量重复任务，必须设计容量/TTL 清理，不能让 registry 无界增长。

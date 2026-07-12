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

## Prompt 与隐私

- Prompt/分类常量由 LLM adapter 单点拥有，不复制到 command/UI。
- 日志不得输出 API key、Authorization header、完整 prompt、完整响应或私人 Skill 内容。
- 默认测试不得访问真实网络。
- 真实 LLM 测试必须同时满足 `#[cfg(windows)]` 和显式环境变量开关，参考 `analyzes_real_fixture_when_explicitly_enabled`。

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

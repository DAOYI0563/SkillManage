# 云同步逐 Skill 安全跳过设计

## Scope

本任务修复本机预览收集阶段的粒度：单个 Skill 无法安全归档时，保留该 key 为本次受保护项，而不是放弃整个 Agent。用户已选择删除两个超大的 Claude Skill；因此不引入自动 `.venv` 排除。

## Data Flow

```text
已扫描的本机 Skill
  -> package_skill()
  -> 成功：LocalSnapshot.entries + paths
  -> 失败：LocalSnapshot.protected_keys[key] = 安全原因
  -> plan_sync_with_protected_keys()
  -> CloudSyncOperation::Skip
  -> 既有 CloudSyncDialog 展示 reason，执行时不写本机或云端
```

`protected_keys` 是 application/domain 内部数据，不进入 WebDAV 清单、SQLite、持久化同步基线或新的 IPC DTO。预览仍通过既有 `CloudSyncOperation` 传递 skip 项。

单个 Agent 的 entries、paths 与 protected keys 先写入局部集合。只有管理边界和 active/inactive 目录名唯一性等 Agent 级校验全部通过后才合并到全局快照；若后续发现 Agent 级异常，三类局部状态一起丢弃，保持整 Agent 跳过语义。

## Tombstone Protection

`materialize_local_entries()` 当前会为在线 Agent 中缺失的基线 key 生成 tombstone。新增受保护 key 集合后：

- 被保护 key 不得被物化为 tombstone。
- 规划时必须先输出 `Skip`，即使本地/云端版本表面相同；这样 UI 明确说明本轮没有处理它。
- 受保护 key 必须并入规划 key 集合，保证首次同步也显示该项。
- `same_snapshot()` 比较受保护 key/原因，避免预览期间安全状态变化后继续执行旧预览。

这避免“安全打包失败 -> 本机快照缺失 -> 云端删除/下载”的数据损失路径。

## Snapshot Freshness

`CloudSyncEntry.changed_at` 是本次本机快照的采集时间，不能作为预览执行前的内容版本比较字段。`same_snapshot()` 必须比较 key、state、content hash 和 status，以及 `protected_keys`、online agent 与 target；忽略仅用于 manifest 历史/展示的时间字段。远端仍使用 ETag 比较，真实本机版本或 protected reason 改变仍使预览失效。

## Error Presentation

对 `CloudArchiveUnsafe` 使用受控的、无路径/无内容的归档原因；I/O 或其他内部错误使用通用“无法安全读取”说明。每条消息必须包含“本次不会写入、删除或覆盖该项”的语义。不得向 UI 传输原始 I/O 路径或 debug 字符串。

## Limits and Compatibility

- `MAX_ARCHIVE_BYTES`: 64 MiB -> 128 MiB，并作为归档、WebDAV 上传前检查、下载 `Content-Length` 和下载实际字节检查的唯一来源；删除独立的 transport 上限。
- `MAX_UNPACKED_BYTES` 保持 256 MiB。
- `MAX_FILE_COUNT` 保持 10,000。
- 现有 ZIP traversal、symlink/junction、普通目录、`SKILL.md`、ETag 与冲突处理不变。

128 MiB 覆盖当前两个 Codex 图像 Skill 的约 72–78 MiB 压缩包，同时仍对下载内存和传输大小维持明确上界。

## Deletion Handling

只对用户明确指定的两个 Claude 根目录执行删除。两项均已核验为 `/home/<user>/.claude/skills` 的直接子普通目录；因目录所有权导致回收站移动被拒绝，在用户明确授权后以 root 权限永久删除。未触碰 SQLite，后续应用扫描会自然移除过期索引。该删除不在回收站中，不能恢复。

## Tests

- domain：被保护 key 有基线/远端记录时生成 Skip 而非 tombstone、download 或 delete。
- application：一个 Agent 内一项归档失败时，其余正常 Skill 仍产生可同步快照；Skip reason 不含文件路径。
- application/domain：相同本机版本但不同 `changed_at` 可执行；内容哈希、status 或 protected reason 改变仍拒绝旧预览。
- archive / transport：保留现有限制，并验证新的 128 MiB 共享常量边界、上传和下载原因映射。
- quality：`npm run check`、Windows `scripts/check-rust-windows.cmd`、新安装包和 SHA-256 校验。

## Rollback

代码回滚只恢复此前 64 MiB / Agent 级跳过行为；不会改变本地 Skill 或云端清单。两个 Claude Skill 当时因权限限制按用户授权永久删除，不在回收站中，代码回滚无法恢复它们。

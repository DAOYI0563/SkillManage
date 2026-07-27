# 云同步逐 Skill 安全跳过实施计划

## 1. 删除确认的超大 Claude Skill（已完成）

1. 解析并核验 `paper-research-workbench`、`paper-research-workbench-1` 都是 Claude Skills 根目录的直接普通子目录。
2. 回收站移动因目录权限被拒绝；在用户明确授权后以 root 权限永久删除，确认原路径不存在。该删除不能从回收站恢复。
3. 不直接写 SQLite；应用下次扫描/云同步预览负责刷新索引。

## 2. 保护性快照与规划

1. 在 `LocalSnapshot` 增加内部 protected key -> safe reason 集合。
2. `collect_agent_snapshot()` 遇到单项 `package_skill` 失败时记录 protected key 并继续；其他 Agent 级完整性失败保持现状。
3. 为 `plan_sync()` 增加受保护 key 规划入口，禁止物化 tombstone 并输出 Skip。
4. 更新预览过期比较，使 protected 状态变化使旧 preview 失效。
5. 使用现有 `CloudSyncOperation::Skip.reason`，不新增 IPC 合同或 React 组件。
6. 让本机 snapshot 比较复用同步版本语义，忽略每次采集生成的 `changed_at`，并为“时间变化但内容不变”添加应用级回归。

## 3. 归档限制与测试

1. 将压缩包上限调整为 128 MiB，归档和 WebDAV 上传/下载检查共享同一常量，其他上限不变。
2. 添加纯 domain 回归：protected key 不得变为 tombstone/download/delete。
3. 添加 application 回归：同 Agent 中安全 Skill 仍被保留，失败 Skill 为 Skip，且原因不泄露路径。
4. 回归旧 64 MiB 以上对象仍可由 WebDAV transport 处理，再运行完整质量门禁。

## 4. 打包与实际验证

1. 运行 `npm run check`。
2. 在 Windows 运行 `scripts/check-rust-windows.cmd`。
3. 重新构建 NSIS、MSI、便携 ZIP；校验 `SHA256SUMS.txt`。
4. 用当前本机 Skill 根目录重新评估归档限制：Codex 的两个图像 Skill 应低于 128 MiB；已删除的 Claude 项不再参与预览。

## Rollback Points

- 两个已授权删除项未进入系统回收站，无法通过代码或回收站恢复。
- 代码与打包在独立提交中；未通过验证时不覆盖现有发布结论。

## 执行记录（2026-07-23）

- 根因：预览和执行都会重新采集本机 Skill；`CloudSyncEntry::changed_at` 是采集时间，但旧 `same_snapshot()` 直接比较完整 entry，因此内容不变也会被误判为 `cloud_preview_stale`。
- 修复：领域层新增按 key、state、content hash、status 比较的同步版本 helper；预览新鲜度继续严格比较 protected key/reason、online agent、target 和远端 ETag，但忽略 `changed_at`/`deleted_at`。
- 回归：Windows 全量 Rust 47/47 通过；`npm run check` 通过；pending preview 的 `changed_at` 被刻意修改后仍可上传，真实 hash/status、protected reason 和远端 ETag 变化仍会拒绝旧预览。
- 产物：重新生成 NSIS、MSI、便携 ZIP 和 `SHA256SUMS.txt`，四项校验通过。
- 后续实机上传发现约 72–78 MiB 的 Codex Skill 仍报“上传的 Skill 包超过安全上限”。根因是 `WebDavClient` 保留独立 64 MiB `MAX_OBJECT_BYTES`；已删除该重复常量，上传、下载声明长度与下载实际字节均改为复用 `MAX_ARCHIVE_BYTES`，并新增 transport 回归。
- 最终验证：`npm run check` 通过；Windows `scripts/check-rust-windows.cmd` 通过，Rust 48/48；重新生成 `artifacts/SkillManage-0.2.1` 的 EXE、NSIS、MSI、便携 ZIP 与 `SHA256SUMS.txt`，四个文件均通过 `sha256sum -c`。
- 收尾复核（2026-07-27）：`trellis-check` 发现 protected key 若先写入全局快照、随后同 Agent 才触发重名/管理边界失败，会破坏整 Agent 跳过语义。现改为 Agent 局部暂存并在完整校验后合并，新增回归；`npm run check`、Windows format/check/Clippy 与 Rust 49/49 全部通过，并按最终源码重新生成 EXE、NSIS、MSI、便携 ZIP，四项 SHA-256 校验通过。

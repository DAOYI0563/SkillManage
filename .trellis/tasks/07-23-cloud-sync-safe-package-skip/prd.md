# 修复云同步安全打包跳过

## Goal

让一个无法安全打包的本机 Skill 只影响自身，而不阻断同一 Agent 的其他安全 Skill 同步；同时保留删除/覆盖保护，并使当前 Codex 图像类 Skill 能在合理的包大小上限内同步。

## Confirmed Facts

- `src-tauri/src/application/cloud_sync.rs:499-506` 会在任意 `package_skill()` 失败后直接返回，丢弃此前已收集的整个 Agent 快照。
- `src-tauri/src/domain/cloud_sync.rs:38-68` 会把在线 Agent 中缺失的基线条目物化为 tombstone；因此不能仅把上述 `return` 改为 `continue`，否则无法打包的本机 Skill 可能被误判为删除。
- `src-tauri/src/infra/skill_archive.rs` 原有限制压缩包 64 MiB、未压缩内容 256 MiB、文件数 10,000；随后发现 `src-tauri/src/infra/webdav.rs` 的独立 64 MiB transport 限制会在实际上传时继续拒绝 128 MiB 以内的归档。
- 用户确认删除 Claude 的 `paper-research-workbench` 与 `paper-research-workbench-1`：两者各含约 69,378 个文件、约 10.6 GB，主要是 `tool/.venv`，超出文件数和内容上限。
- Codex 的 `academic-figure-skill` 与 `nuwa-skill` 按 Deflate 测算分别约 77.5 MiB、72.3 MiB；未超过 256 MiB 内容上限，但超过当前 64 MiB 压缩包上限。
- 未发现上述两个 Agent 根目录中的符号链接或特殊文件。
- `collect_agent_snapshot()` 每次会为本机 present entry 写入新的 `changed_at`；`same_snapshot()` 原先比较完整 entry，导致仅采集时间变化也会触发 `cloud_preview_stale`。

## Requirements

1. 永久删除用户确认的两个 Claude Skill；不得删除或移动其他 Claude Skill，也不得直接修改 SQLite 索引。
2. 对单个 Skill 的打包失败生成稳定的逐项 `skip` 预览操作，显示 Agent、目录名和不泄露路径/内容的安全原因。
3. 被保护性跳过的 Skill 不得在本次预览或执行中上传、下载、删除、覆盖，也不得因缺失快照产生 tombstone；同一 Agent 的其他安全 Skill 仍按正常三方差异规则同步。
4. 保持已有 Agent 级安全失败（离线、管理边界异常、active/inactive 重名）为整 Agent 跳过；本任务只改变单项打包失败的处理。
5. 将压缩包最大尺寸从 64 MiB 提升至 128 MiB，并让归档、WebDAV 上传和下载检查共享该上限；保留 256 MiB 未压缩内容、10,000 文件、普通目录、无链接和安全解包等限制。
6. 复用现有 `CloudSyncOperation::Skip.reason` 与前端展示，不新增组件私有 IPC 或自动忽略 `.venv` 的规则。
7. 预览新鲜度只比较本机同步相关版本（key、state、content hash、status）和保护状态，不得因本次采集时间不同而失效；真实本机内容、远端 ETag 或保护状态变化仍必须失效。

## Acceptance Criteria

- [x] 两个指定 Claude 目录已永久删除且不在 Claude Skills 根目录下；其余 Claude 根目录保持 35 个。由于原目录权限限制，删除未进入回收站，不能从回收站恢复。
- [x] 一个超限/不安全的本机 Skill 在预览中显示为该 Skill 的 `skip`，并提供安全原因；同 Agent 的安全 Skill 仍可出现 upload/download/delete/conflict 预览。
- [x] 有基线或云端记录的被保护 Skill 不会被物化为 tombstone、下载或删除；确认执行后云端清单中该 key 保持不变。
- [x] 128 MiB 以内的压缩包可通过归档与 WebDAV 传输检查；超过 128 MiB 的包仍被拒绝；其他归档安全限制不放宽。
- [x] Rust 单元测试覆盖保护性 skip 的 tombstone 防护与同 Agent 部分可同步行为；前端 typecheck/build、Windows check/Clippy/test 通过。
- [x] 新 Windows 安装包和便携版构建完成，且 SHA-256 清单校验通过。
- [x] 在本机内容不变、仅 `changed_at` 不同的情况下，预览可正常执行；内容哈希、远端或保护状态变化仍返回 `cloud_preview_stale`。

## Out of Scope

- 不新增 `.venv`、`node_modules` 或其他目录的自动排除策略。
- 不把归档上限做成用户可配置项，不改变 WebDAV、凭据或冲突决策协议。
- 不删除 Claude 以外的任何 Skill，不直接改写用户的 WebDAV 数据。

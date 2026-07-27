# 云同步预览时间戳误判复盘

## 1. Root Cause Category

- **Category**：E — 隐式假设；同时暴露了 D — 预览到执行集成测试缺口。
- **Specific Cause**：`collect_agent_snapshot()` 每次采集都写入当前 `changed_at`，而 `same_snapshot()` 比较完整 `CloudSyncEntry`。因此“再次采集”被错误等价为“内容版本变化”。

## 2. Why Fixes Failed

此前的逐 Skill protected Skip 修复正确处理了归档失败和 tombstone 风险，但没有把快照新鲜度从 DTO 的完整相等比较切换到既有的同步版本语义。本次先用人为改变 pending preview 时间戳的回归测试稳定复现，再做单点修复。

## 3. Prevention Mechanisms

| Priority | Mechanism | Specific Action | Status |
|---|---|---|---|
| P0 | Architecture | 领域层集中 `same_entry_versions()`，复用 `versions_equal()`，避免 application 重复字段比较。 | Done |
| P0 | Test coverage | 覆盖仅时间变化可执行、hash/status/protected/ETag 变化仍 stale，以及无真实 WebDAV 的 preview → apply 上传路径。 | Done |
| P1 | Documentation | 在 WebDAV 云同步 code-spec 和跨层检查表明确采集时间不是同步版本。 | Done |

## 4. Systematic Expansion

- **Similar Issues**：`same_manifest_entries()` 仍应保留完整 entry 比较，因为它判断是否需要写回远端 manifest，而不是本机预览新鲜度；已通过调用点审查确认其语义不同。
- **Design Improvement**：所有“预览后执行”流程都应明确区分业务版本字段与采集/展示元数据。
- **Process Improvement**：新 preview/apply 路径必须有一个测试刻意改变无关元数据，避免依赖同一秒采集的偶然通过。

## 5. Knowledge Capture

- [x] 更新 `.trellis/spec/rust-tauri/configuration-llm-jobs.md`。
- [x] 更新 `.trellis/spec/guides/cross-layer-thinking-guide.md`。
- [x] 更新 `.trellis/spec/cross-layer/ipc-data-flow.md`。
- [x] 本项目没有对应的 `src/templates/` 副本，无需模板同步。

## 补充复盘：WebDAV 上传上限漂移

### 1. Root Cause Category

- **Category**：C — 变更传播失败；同时属于代码复用缺口。
- **Specific Cause**：归档层已从 64 MiB 提升到 128 MiB，但 WebDAV adapter 仍拥有独立的 `MAX_OBJECT_BYTES = 64 MiB`。预览会成功生成压缩包，实际 `put_object_if_absent()` 才拒绝上传。

### 2. Why Fixes Failed

首轮验证覆盖了归档边界，却没有覆盖 transport 层的重复限制；因此“128 MiB 可归档”被误解为“128 MiB 可同步”。

### 3. Prevention Mechanisms

| Priority | Mechanism | Specific Action | Status |
|---|---|---|---|
| P0 | Architecture | `webdav.rs` 直接复用 `skill_archive::MAX_ARCHIVE_BYTES`，不再保留 transport 私有数值。 | Done |
| P0 | Test coverage | 回归验证 64 MiB 以上对象通过，超过共享上限仍返回 `CloudArchiveUnsafe`；Windows 全量 Rust 48/48 通过。 | Done |
| P1 | Documentation | 在 WebDAV 规范和代码复用指南中明确四个校验点共享一个安全上限。 | Done |

### 4. Systematic Expansion

- **Similar Issues**：已搜索归档、上传、下载、`Content-Length` 和实际字节检查；本次路径均指向共享常量。
- **Design Improvement**：跨层安全限制必须有唯一所有者，调用方只能导入，不得复制数值。
- **Process Improvement**：调整任何安全限制时，验收要覆盖生成和执行两段链路。

### 5. Knowledge Capture

- [x] 更新 `.trellis/spec/rust-tauri/configuration-llm-jobs.md`。
- [x] 更新 `.trellis/spec/guides/code-reuse-thinking-guide.md`。
- [x] 本项目没有对应的 `src/templates/` 副本，无需模板同步。

## 补充复盘：Agent 级校验前的 protected 状态泄漏

### 1. Root Cause Category

- **Category**：B — 半完成状态；同时属于校验顺序错误。
- **Specific Cause**：普通 entries/paths 先保存在 Agent 局部集合中，但归档失败的 protected key 直接写入全局 snapshot。若后续 Skill 才触发 active/inactive 重名或管理边界异常，函数按既有规则整 Agent 返回，先前的 protected key 却残留在全局规划输入中。

### 2. Why It Matters

planner 会优先把残留 key 转成逐项 Skip，即使该 Agent 未进入 `online_agents`。这破坏“Agent 级完整性失败仍整 Agent 跳过”的不变量，并让一个未通过完整校验的半成品状态跨越 application/domain 边界。

### 3. Prevention Mechanisms

| Priority | Mechanism | Specific Action | Status |
|---|---|---|---|
| P0 | Architecture | entries、paths、protected keys 全部先写 Agent 局部集合，完整校验通过后一次合并。 | Done |
| P0 | Test coverage | 先制造归档失败，再由同目录 active/inactive 重名触发整 Agent 跳过；断言六类全局状态均未合并。 | Done |
| P1 | Documentation | 在 WebDAV code-spec 与跨层检查表加入父级校验前的局部暂存规则。 | Done |

### 4. Final Evidence

- `npm run check` 通过。
- Windows format/check/Clippy 通过，Rust 49/49 通过。
- 最终源码重新生成 EXE、NSIS、MSI、便携 ZIP；`SHA256SUMS.txt` 四项校验通过。

# WebDAV 云同步实施计划

> 前置条件已满足：设计获用户批准，任务已激活并完成实现与自动化验证。

## 实施状态

- [x] 领域差异、冲突决策、tombstone 与安全目录名规则。
- [x] 配置、Credential Manager、系统信任根 HTTPS WebDAV transport 与安全归档。
- [x] 预览缓存、ETag 复核、暂存安装/回滚、30 天历史清理与 Tauri command。
- [x] React 设置、预览、冲突选择、确认执行、结构化结果与本机扫描入口拆分。
- [x] 前端 typecheck/build、Windows fmt/check/clippy/test（40 tests）与跨层静态核对。
- [ ] 用户自有 WebDAV 的手动冒烟：仅在用户于应用中输入自己的地址、用户名和密码后执行，不记录凭据。

## 0. 实施前核对

1. 重新搜索所有即将修改的 command、DTO、配置字段、状态字符串和按钮文本。
2. 阅读 Rust/Tauri、frontend、cross-layer 的具体规范及 `trellis-before-dev`。
3. 确认工作树中仅有既有的 `legacy/python` 删除，不覆盖或恢复它们。
4. 将本任务范围写入 `task.json` 的 related files / notes（如 Trellis 工具支持），并读取 Phase 2.1 上下文。

## 1. 先建纯领域模型与回归测试

文件：

- 新增 `src-tauri/src/domain/cloud_sync.rs`
- 更新 `src-tauri/src/domain/mod.rs`
- 更新 `src-tauri/src/contracts/mod.rs`

工作：

1. 定义清单条目、tombstone、内容快照、预览项、冲突项、冲突决策和结果 DTO。
2. 实现不依赖网络或文件系统的三方 diff：基线 / 本地 / 远端。
3. 为空远端、空本地、状态切换、内容变化、删除、并发修改、keep-both 命名和离线 Agent 写失败用例。
4. 运行 `cargo test --manifest-path src-tauri/Cargo.toml cloud_sync`，先证明差异规则。

验收：所有 DTO serde round-trip，冲突绝不被归为自动操作。

## 2. 配置与凭据安全

文件：

- 更新 `src-tauri/src/infra/config.rs`
- 更新 `src-tauri/src/ports/mod.rs`（若需命名 SecretStore）
- 更新 `src-tauri/src/contracts/mod.rs`

工作：

1. 以 serde 默认字段扩展 `settings.json`，保留既有扁平 LLM 配置的读写兼容。
2. 将凭据 adapter 改成按 account 名称使用，新增 WebDAV 密码条目；`get_webdav_config` 永远不返回密码。
3. 验证 endpoint：HTTPS、无 URL embedded credentials、非空 host；草稿连接测试不保存密码。
4. 为旧 settings 文件、密码不落盘、清除配置、空密码保留旧密码和无效 URL 添加临时目录测试。

验收：用 `rg` 与测试证明密码不会出现在 settings JSON、SQLite、日志或 IPC 读取结果中。

## 3. WebDAV transport 与安全归档

文件：

- 新增 `src-tauri/src/ports/webdav.rs`（或在 `ports/mod.rs` 中导出）
- 新增 `src-tauri/src/infra/webdav.rs`
- 新增 `src-tauri/src/infra/cloud_sync_state.rs`
- 更新 `src-tauri/src/infra/mod.rs`
- 更新 `src-tauri/Cargo.toml` 和 `src-tauri/Cargo.lock`

工作：

1. 定义可 fake 的 WebDAV transport；实现 `PROPFIND`、`MKCOL`、`GET`、`PUT`、`DELETE`、ETag 读取与条件清单写入。
2. 实现 `SkillManage/`、`objects/`、`history/` 的受限 URL join，拒绝跳出专用目录。
3. 实现确定性 hash/ZIP 打包及安全解包：排序、普通文件检查、路径 traversal/symlink 拒绝、`SKILL.md` 验证、大小上限。
4. 实现 `cloud-sync-state.json` 的原子写入，含 ETag 和上次完整成功清单，不含密码或绝对路径。
5. 以 fake transport 测试认证/状态码映射、ETag 412、目录已存在、对象去重、历史清理和无网络默认测试。

验收：不依赖真实 WebDAV 的测试覆盖全部协议分支；任何解包错误不产生目标目录。

## 4. 应用编排和安全本机应用

文件：

- 新增 `src-tauri/src/application/cloud_sync.rs`
- 更新 `src-tauri/src/application/mod.rs`
- 更新 `src-tauri/src/infra/scanner.rs` / `filesystem.rs`（只增加必要的 staging 安装与 rollback helper）

工作：

1. 预览前同步在线 Agent 的本机索引，构建当前快照，离线路径只产生 skip。
2. 将三方 diff 转为预览，缓存短生命周期 preview id 与本机/远端前置条件。
3. `apply` 时复核 ETag 和 hash；先上传对象/历史，再条件发布清单，最后 staging 下载、替换、删除并重新扫描受影响 Agent。
4. 实现本地单项 rollback 与部分失败汇总；只有完整成功才推进 cloud sync state。
5. 为跨卷、UNC/WSL UNC、tombstone、远端过期、替换失败和重试预览添加临时目录测试。

验收：失败不会破坏既有 Skill 或越过 Agent 根目录；`If-Match` 冲突不会覆盖远端。

## 5. IPC 接线与应用装配

文件：

- 更新 `src-tauri/src/commands/mod.rs`
- 更新 `src-tauri/src/lib.rs`
- 更新 `src-tauri/src/error.rs`

工作：

1. 添加配置读取/测试/保存/清除、预览和执行 commands；所有阻塞文件与 WebDAV 操作经明确阻塞边界。
2. 为认证、不可达、协议、条件冲突、预览过期、归档与部分失败提供稳定错误 code/message。
3. 注册所有 command；核对命名、参数 key 与 Rust contract 一致。
4. 单元测试 command 与 service 的错误映射，不输出凭据。

验收：`generate_handler!`、Rust commands、`frontend/src/api.ts` 三处命令清单完全对应。

## 6. React 设置、预览与结果

文件：

- 更新 `frontend/src/api.ts`
- 更新 `frontend/src/components/SystemSettingsDialog.tsx`
- 新增 `frontend/src/components/CloudSyncDialog.tsx`
- 更新 `frontend/src/main.tsx`
- 更新 `frontend/src/styles.css`

工作：

1. 在系统设置中增加 WebDAV 地址/用户名/密码、测试、保存、断开与安全说明；禁止回显密码。
2. 将原“☁ 同步”改为本地扫描，增加独立的云同步入口；未配置时引导设置。
3. 实现预览弹窗、按 Agent 分组、冲突选择、确认门禁、执行中禁用和结构化结果显示。
4. 成功或部分成功后刷新 agents/skills；不根据错误文本做分支。
5. 执行 `npm --prefix frontend run typecheck` 和 `npm --prefix frontend run build`。

验收：组件不直接调用 Tauri；所有 command 仅经 `frontend/src/api.ts`；破坏性下载/删除在 UI 中展示精确影响范围。

## 7. 全量验证、评审与 Windows 冒烟

1. `cargo fmt --manifest-path src-tauri/Cargo.toml --check`
2. `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`
3. `cargo test --manifest-path src-tauri/Cargo.toml`
4. `npm --prefix frontend run typecheck`
5. `npm --prefix frontend run build`
6. 在 Windows 执行 `scripts\check-rust-windows.cmd`。
7. 在用户自行填入的 WebDAV 配置上手动验证：测试连接、首上传、第二设备下载、内容冲突、状态冲突、删除与 30 天历史可见性；不得在日志/仓库保存服务器或凭据。
8. 运行 S.U.P.E.R checklist，检查跨层 DTO、HTTPS/证书、凭据、UNC/WSL 与部分失败语义。

## 回滚点

- Rust/前端每完成一个阶段先运行相应测试；依赖变更单独审查 `Cargo.lock`。
- 发布前若真实 Windows/WebDAV smoke 失败，保留本地 feature 改动但不改变用户的既有本地同步行为。
- 运行时通过“断开云同步”删除本机配置与凭据；远端 `SkillManage/` 内容只有用户在确认的历史/删除界面中才可清除，避免误删云端资料。

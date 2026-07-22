# WebDAV 云同步设计

## 设计状态

用户已于 2026-07-22 确认并授权实施。代码与自动化验证已完成；真实 WebDAV 服务冒烟仅在用户于应用设置中提供自己的地址和凭据后执行，凭据不会进入仓库或聊天记录。

## 已冻结的产品边界

- 同步对象仅为 Skill 目录内容及 active/inactive 状态；不上传本机路径、LLM 配置、分析元数据或任何凭据。
- WebDAV 使用 HTTPS + Basic Authentication（用户名和密码/应用专用密码）；密码只进入 Windows Credential Manager。
- 用户填写的地址是父目录，应用仅拥有其下的 `SkillManage/` 子目录。
- 同步由用户手动发起，固定为“预览 → 用户确认 → 执行”；没有后台定时同步。
- 云端以 Agent 名称区分记录；只恢复到本机已配置且同名的 Agent。
- 两端同时修改时绝不自动覆盖，用户逐项选择保留本地、采用云端或保留两者。
- 删除通过 tombstone 跨设备传播，云端保留历史清单 30 天；MVP 不做客户端侧端到端加密。

## 方案比较

| 方案 | 优点 | 风险 / 缺点 | 结论 |
|---|---|---|---|
| 直接镜像远端目录树 | 云端可直接浏览原文件 | 递归 WebDAV 调用多，无法原子发布整项 Skill，跨设备冲突与历史回滚复杂 | 不采用 |
| 上传整个 SQLite 数据库 | 开发量小 | 会携带本机路径与非目标数据；无法按 Agent / Skill 恢复，也会破坏现有数据库兼容边界 | 不采用 |
| 不可变 Skill 包 + 版本化清单 | 单个 Skill 可校验、可去重；清单条件更新可避免丢失更新；历史与冲突可控 | 需要安全打包/解包与本地基线状态 | **采用** |

## 总体架构

```text
React 设置页 / 预览弹窗
        │ typed IPC
        ▼
Tauri commands
        │ validate / invoke
        ▼
CloudSyncService（应用编排）
  ├─ SkillEngine / SqliteRepository：读取并安全应用本地 Skill
  ├─ CloudSyncStateStore：保存本机上次成功同步的基线
  ├─ WebDavTransport port：远端清单、对象包、ETag 条件写入
  └─ ConfigStore：端点、用户名和 Credential Manager 密码
        │
        ▼
HTTPS WebDAV: SkillManage/
```

`domain/cloud_sync.rs` 只负责纯数据模型、清单规范化、三方差异计算和冲突分类；不依赖 Tauri、SQLite、reqwest 或 Windows API。网络、归档和本地文件操作留在 infrastructure / application 边界。

## 远端数据格式

应用仅访问下列路径：

```text
<user-webdav-root>/SkillManage/
├─ manifest.json
├─ objects/<sha256>.zip
└─ history/<utc-timestamp>-<old-etag>.json
```

- `objects/` 中的 ZIP 是一个 Skill 目录的安全、确定性打包结果。包内只允许普通文件和相对路径；不允许符号链接、junction、绝对路径、`..` 或缺少 `SKILL.md` 的内容。
- SHA-256 由按 UTF-8 相对路径排序后的文件路径和字节内容计算；文件时间、权限等机器属性不参与。相同内容只上传一次。
- `manifest.json` 只存可移植元数据，不含路径、用户名、密码、API key 或 LLM 字段。示意如下：

```json
{
  "schema_version": 1,
  "updated_at": "2026-07-22T10:00:00Z",
  "entries": [
    {
      "agent_name": "Codex",
      "directory_name": "paper-search",
      "state": "present",
      "content_hash": "<sha256>",
      "status": "active",
      "changed_at": "2026-07-22T10:00:00Z"
    },
    {
      "agent_name": "Claude",
      "directory_name": "old-skill",
      "state": "deleted",
      "deleted_at": "2026-07-22T10:00:00Z"
    }
  ]
}
```

- 逻辑身份是 `agent_name + directory_name`，而非 frontmatter 显示名称或本机绝对路径；因此同名 Skill 与同内容的不同 Agent 均可正确处理。
- 每次成功发布新清单前，先把已读取的旧清单写为 `history/` 文件。清理任务只删除 30 天前的历史清单和不再被当前/保留历史引用的对象包；清理失败只产生警告，不能回滚已完成同步。

## WebDAV 协议与并发控制

- 连接校验拒绝非 `https`、URL 中嵌入用户名/密码、空主机和证书错误；端点可以包含正常的 WebDAV 路径。
- 使用 Basic Auth；请求日志只记录安全的错误分类和短路径，不记录 Authorization、密码或完整私人内容。
- 以 `PROPFIND`（Depth 0/1）读取目录和 `manifest.json` 的 ETag；以 `MKCOL` 创建专用目录；以 `GET`/`PUT` 传输对象和清单。
- 对 `manifest.json` 使用 `If-Match: <etag>` 更新；首次创建使用 `If-None-Match: *`。收到 412 或 ETag 变化时，丢弃预览并要求重新预览，不会覆盖他人更新。
- 将对象包和历史清单先上传，再条件发布 `manifest.json`。对象是不可变的，未被清单引用的上传残留可以在后续清理。

这利用 RFC 4918 的集合、条件请求与锁冲突语义；Nextcloud 的 WebDAV 文档也明确支持 Basic Auth、`PROPFIND`、ETag、`PUT` 和 `MKCOL`：

- https://www.rfc-editor.org/rfc/rfc4918.html
- https://docs.nextcloud.com/server/latest/developer_manual/client_apis/WebDAV/basic.html

## 本机基线与预览

`%LOCALAPPDATA%/SkillManage/cloud-sync-state.json` 保存上一次**完整成功**同步的远端 ETag 与清单快照。它不存密码，也不存本机绝对路径。预览时：

1. 对在线 Agent 先重新扫描本机索引；离线 Agent 标记为跳过，绝不推断其为删除。
2. 从每个直接子 Skill 目录生成当前 `content_hash + status` 快照，跳过 `.system` 和任何不符合安全边界的目录。
3. 读取远端清单及 ETag；结合本机基线做三方比较。
4. 输出 upload、download、delete、skip 与 conflict 项。远端为空时为上传预览；本机为空时为下载预览；没有基线且两端同键均存在但不相同，则为初始冲突。
5. UI 必须在所有 conflict 都有选择后才允许执行。

差异规则：仅一侧相对基线变化则该侧为来源；两侧同样变化时无操作；两侧不一致变化时为冲突。tombstone 被当作一个明确版本，避免永久删除的 Skill 在另一设备上“复活”。

## 冲突与应用语义

| 用户选择 | 最终清单 | 本机结果 |
|---|---|---|
| 保留本地 | 本地版本成为当前记录 | 保持本机内容；如远端已不同，则上传本地包 |
| 采用云端 | 云端版本保持当前记录 | 下载到 staging，验证后安全替换本机目录；若为 tombstone，则安全删除 |
| 两者保留 | 本地保留原 key，云端版本生成可见的 `-cloud-<short-hash>` 新目录 key | 本机保留原目录，并将云端版本安装为该新目录 |

下载、替换和删除均通过 staging/备份/恢复路径完成：先校验 ZIP 与 `SKILL.md`，再在目标 Agent 根目录或其 `.disabled` sibling 下操作。任何单项本地文件失败都不能破坏既有目标目录；本机索引只在变更 Agent 成功重新扫描后更新。

发布远端清单后若某个本机应用项失败，结果标记为部分失败，本机基线不前进；下一次预览会把远端正确状态再次呈现为待修复项。这样不会把本机失败误记为已同步。

## 配置、凭据与 IPC 合同

### 配置与凭据

- 在现有 `settings.json` 的兼容结构中增加 `webdav.endpoint` 与 `webdav.username`，并保留现有 LLM 字段。
- 将现有单一 Credential Manager adapter 泛化为命名凭据存储，保留 `llm-api-key`，新增 `webdav-password`。读取 WebDAV 配置永远不返回密码。
- 空密码在编辑已有配置时表示“保留现有密码”；提供显式“断开云同步”操作才删除本地 WebDAV 配置和凭据。

### 新增 Rust DTO / commands

| Contract / command | 责任 |
|---|---|
| `WebDavConfig` | 无密码的配置视图：`configured`、`endpoint`、`username` |
| `WebDavConfigUpdate` | 编辑输入：endpoint、username、可选 password |
| `test_webdav_connection` | 仅验证草稿连接与专用目录权限，不保存草稿密码 |
| `update_webdav_config` / `clear_webdav_config` | 安全持久化或清除配置与凭据 |
| `CloudSyncPreview` / `CloudSyncOperation` / `CloudSyncConflict` | 预览的稳定、可序列化 IPC 形状 |
| `preview_cloud_sync` | 生成仅内存有效的预览标识和操作列表 |
| `apply_cloud_sync` | 接收预览标识与所有冲突决策，复核 ETag/本机快照后执行 |
| `CloudSyncResult` | 上传、下载、删除、跳过、冲突、警告和部分失败汇总 |

`apply_cloud_sync` 只接受由本进程生成且尚未失效的预览标识；远端 ETag 或本地 hash 改变时返回稳定的 `cloud_preview_stale` 错误码。新增错误分类至少覆盖：配置无效、认证失败、远端不可用、协议不兼容、条件写冲突、预览过期、归档不安全和本地部分失败。

## UI 设计

- 系统设置对话框增加“WebDAV 云同步”分区：地址、用户名、密码、测试连接、保存、断开。密码不会回显；界面提示 HTTPS、专用目录和“服务端可读取内容”的 MVP 边界。
- 现有工具栏的“☁ 同步”改名为“↻ 扫描本地”，保持其现有本地扫描语义；另增“☁ 云同步”。未配置时按钮引导进入设置。
- `CloudSyncDialog` 展示预览摘要和按 Agent 分组的上传/下载/删除/跳过/冲突项。冲突提供三个显式选项，未全部选择时禁用确认。
- 执行中禁用重复操作；完成后显示结构化汇总和警告，并刷新 Agent 与 Skill 列表。

## 文件与模块边界

| 文件 | 计划职责 |
|---|---|
| `src-tauri/src/contracts/mod.rs` | 唯一 IPC/序列化 DTO 所有者 |
| `src-tauri/src/domain/cloud_sync.rs` | 纯清单、hash 快照、三方 diff 与冲突决策 |
| `src-tauri/src/ports/mod.rs` | WebDAV transport 所需的替换接口 |
| `src-tauri/src/infra/config.rs` | 配置升级与命名凭据存储 |
| `src-tauri/src/infra/webdav.rs` | HTTPS Basic Auth、WebDAV XML/ETag、对象/历史传输 |
| `src-tauri/src/infra/cloud_sync_state.rs` | 原子读写本机基线状态 |
| `src-tauri/src/application/cloud_sync.rs` | 预览、条件发布、staging 应用与结果编排 |
| `src-tauri/src/infra/scanner.rs` / `filesystem.rs` | 仅增加经过边界校验的云端安装/替换辅助，不在 UI 或 transport 中写本机 Skill |
| `src-tauri/src/commands/mod.rs`、`src-tauri/src/lib.rs` | command 参数转换、阻塞边界和注册 |
| `frontend/src/api.ts` | 唯一 Tauri 调用与 TypeScript DTO 镜像 |
| `frontend/src/components/SystemSettingsDialog.tsx`、`CloudSyncDialog.tsx`、`main.tsx`、`styles.css` | 表单、预览确认、调用编排与展示 |

## 依赖、兼容与回滚

- 复用现有 `reqwest` + rustls；为 WebDAV `PROPFIND` XML、SHA-256 与 ZIP 安全打包添加直接、锁定版本的依赖。不得启用 native-tls 或绕过证书校验。
- 新增本机状态 JSON，不迁移既有 `skills` 表，避免把远端同步状态混入业务索引；`settings.json` 新字段必须 serde 默认兼容旧版本。
- 所有默认测试使用 fake transport 与临时目录，不访问真实 WebDAV、真实凭据或私人 Skill。
- 远端历史和不可变对象使误删可在 30 天内恢复；失败后的安全策略是保留本机既有目录、保留旧同步基线并要求重新预览。

## 验证策略

- domain：hash 稳定性、状态变更、首次同步、两端变更、tombstone、三种冲突选择和未匹配 Agent。
- infra：HTTPS/URL 验证、无秘密配置持久化、WebDAV XML/ETag 解析、条件请求和 fake transport 行为。
- 文件安全：ZIP traversal/symlink 拒绝、缺失 `SKILL.md`、staging rollback、Windows/UNC/WSL UNC 边界与离线 Agent。
- 跨层：DTO 序列化、command 注册/API wrapper 一致、前端 typecheck/build、部分失败与过期预览交互。
- 真实 Windows：在用户自有 WebDAV 上做手动 smoke test，不将地址、用户名或密码写入测试、日志或仓库。

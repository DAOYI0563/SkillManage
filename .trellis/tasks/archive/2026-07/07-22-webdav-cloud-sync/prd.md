# WebDAV 云同步

## Goal

为 SkillManage 增加基于 WebDAV 的云同步能力，让用户能够在受控、可恢复的前提下把所管理的 Skill 数据同步到自己的 WebDAV 存储。

## Background and Confirmed Facts

- 当前工具的“同步”只会重新扫描本地 Agent 的 Skills 根目录，并不访问云端（`frontend/src/main.tsx:198`，`src-tauri/src/infra/scanner.rs:24`）。
- 应用为 Windows Tauri + Rust + React；Tauri command 是前端与后端的边界（`src-tauri/src/lib.rs:68`，`frontend/src/api.ts:1`）。
- LLM 设置已使用本地 `settings.json` 保存非敏感配置，并通过 Windows Credential Manager 保存密钥（`src-tauri/src/infra/config.rs:44`）；WebDAV 凭据必须复用同一安全原则，不能写入 SQLite、日志或云端清单。
- 当前 Skill 的真实内容位于用户配置的本地、UNC 或 WSL UNC 根目录；现有 active/inactive 状态通过本地目录移动表达（`src-tauri/src/infra/scanner.rs:176`）。

## Requirements

- MVP 仅同步 Skill 包内容及其 active/inactive 状态；不上传 Agent 本机路径、WebDAV 凭据、LLM 配置或 API key。
- 提供 WebDAV 服务器地址、用户名和密码的配置界面，并可在保存前验证连接；密码只保存到 Windows Credential Manager，用户不需要也不应在聊天中提供密码。
- 将用户填写的 WebDAV 地址视为父目录；应用只创建并管理其中的 `SkillManage/` 专用子目录，绝不扫描、修改或删除同级的其他云端文件。
- 界面只提供一个手动“云同步”入口：先读取两端清单并展示上传、下载与冲突预览，用户确认后才进行任何云端或本地写入。
- 云端清单按 Agent 名称保存 Skill 的独立记录和状态，不上传设备路径；另一设备只会向同名且已配置的 Agent 恢复内容，未匹配的 Agent 不会被自动创建或写入。
- 仅接受受系统信任证书保护的 `https://` WebDAV 地址；拒绝明文 HTTP 与自签名证书连接。
- 永久删除跨设备传播，但必须以删除标记和云端历史副本实现：预览并确认后才执行，历史副本保留 30 天供恢复。
- MVP 不提供客户端侧端到端加密；依赖 HTTPS、WebDAV 账户权限与专用目录保护，并应提示用户不要同步含密钥的 Skill。
- 提供用户主动触发的云同步流程；不得在未明确启用时自动上传或下载。
- 云端数据、认证凭据、本地 Skill 文件和数据库索引之间的边界必须明确，并且同步失败不得损坏本地 Skill。
- 同步过程必须报告可理解的进度、成功、失败和冲突结果，且不得泄露密码、Authorization 请求头或私人 Skill 内容到日志。
- 当同一 Skill 的本地与云端版本均发生变化时，系统不得自动覆盖；必须展示冲突并让用户选择保留本地、采用云端或同时保留为副本。
- 需要定义首次同步、云端为空、离线和部分失败时的行为。

## Acceptance Criteria

- [x] 用户可安全配置并验证 WebDAV 连接，密码仅保存在操作系统凭据存储中。
- [x] 应用只在已确认的 `SkillManage/` 专用云端目录内读写，且会在缺少创建权限时明确报错。
- [x] 用户可从界面手动启动一次同步，并获得结构化结果与可操作错误信息。
- [x] 每次会影响本机 Skill 或云端清单的写入前都展示同步预览；取消后不改变本机 Skill 内容/状态或云端内容（预览可按已确认设计刷新本机索引）。
- [x] 相同名称的不同 Agent Skill 在云端保持独立；设备路径与未配置 Agent 不会被同步写入。
- [x] 连接校验会拒绝非 HTTPS 或证书不受信任的 WebDAV 地址，且不会在日志中泄露认证信息。
- [x] 已确认的永久删除会跨设备传播，且在 30 天内可从云端历史副本恢复；未确认的同步预览不会删除任何内容。
- [x] MVP 不要求额外恢复口令或客户端侧加密；界面明确说明云端服务端可读取同步内容的边界。
- [x] 同步可以安全处理 Windows、本地 UNC 和 WSL UNC 管理的 Skill 路径，且不会越过各 Agent 的管理边界。
- [x] 在网络中断、认证失败、远端不可用或本地文件操作失败时，本地已有 Skill 与索引保持可用。
- [x] 多端冲突会展示上述三个显式选项；未做选择前不会覆盖任何一方的数据。

## Out of Scope for MVP

- 自动后台定时同步。
- 把 WebDAV 作为 Agent 的实时 Skills 根目录。
- 同步 AI 分析元数据、Agent 本机路径、密码、API key 或 LLM 配置。
- OAuth / Bearer Token / 匿名 WebDAV 认证，HTTP、自签名证书以及客户端侧端到端加密。
- 自动合并同一 Skill 的冲突、自动跨 Agent 广播以及未预览的写入。

## Verification

- npm run check 已通过：前端 TypeScript 检查、production build 与 Rust 格式检查均为绿色。
- scripts/check-rust-windows.cmd 已通过：Windows check、Clippy 与 40 个 Rust 单元测试全部成功。
- 真实 WebDAV 服务器的冒烟（连接、首上传、第二设备下载、冲突、删除/历史）待用户在应用内提供其私有配置后执行；地址、用户名和密码不会写入任务文件、日志或仓库。

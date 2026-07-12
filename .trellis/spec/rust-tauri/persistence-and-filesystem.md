# SQLite、Windows 路径与文件安全

## 数据位置与兼容

默认数据根由 `src-tauri/src/lib.rs::app_data_root()` 解析：

```text
%LOCALAPPDATA%/SkillManage/
├── data/skillmanage.db
└── settings.json
```

SQLite 实现位于 `src-tauri/src/infra/db.rs`。`SqliteRepository::initialize()`：

1. 创建父目录。
2. 读取 `PRAGMA user_version`。
3. 旧数据库迁移前创建 `skillmanage.db.backup-<timestamp>`。
4. 执行幂等 schema。
5. 通过 `ensure_skill_columns()` 补齐旧列和状态兼容。

任何 schema 变化都必须保留旧数据库升级路径、迁移前备份和 fixture/副本测试。不得只验证全新空库。

## SQL 所有权

目标规则是 repository 成为 SQL 唯一入口：

- connection 配置、schema、查询、事务和 row -> contract 映射属于 `SqliteRepository`。
- domain、commands 和 UI 禁止出现 SQL。
- service 需要新查询或 mutation 时，先给 repository 增加具名方法。

现状热点：`infra/scanner.rs` 通过 `repo.connect()` 执行部分 upsert、索引清理和状态更新 SQL。它是迁移后遗留，不是新代码范例；新增 SQL 不得继续散落到 scanner/application。

## 事务与文件系统顺序

- 纯数据库多步更新使用 transaction。参考 `update_agent_path()` 同时更新路径、清空旧索引并 commit。
- 更新 Agent 路径只清理数据库索引，不移动或删除旧目录文件。
- 文件状态切换先完成物理移动，再更新 DB；若 DB 更新失败，尝试把目录移回。参考 `SkillEngine::set_status()`。
- 跨 Agent 复制后同步索引；同步失败则删除刚复制的目录作为补偿。
- 永久删除先通过安全检查并删除文件，再删除 DB 记录。

新增跨资源操作必须写明失败点和补偿行为，不能留下“目录已动、DB 未动”或相反的半完成状态。

## 路径表示

`WindowsFileSystem::storage_path()` 将反斜杠转为 `/` 并移除尾部 `/`，用于持久化和比较；UI 仍可展示该稳定字符串。

输入规范化支持：

- `C:\Users\...` 盘符路径。
- `\\server\share\...` UNC/网络路径。
- `\\wsl.localhost\Ubuntu\...` WSL UNC 路径。
- 中文、空格与用户填写的其他 Windows 可访问路径。
- `~/` / `~\` 使用 `USERPROFILE`（回退 `HOME`）展开。

输入不得包含 `..`。不要假设固定用户名、固定 WSL 发行版或路径当前在线。

## Offline 语义

Agent 根目录暂时不可访问时：

- `sync_agent()` 返回 `offline: true` 和错误说明。
- 保留已有 active/inactive 索引。
- `removed` 必须为 0。
- UI 显示路径离线，而不是“Skill 已删除”。

任何扫描优化都不得把 I/O failure、网络盘休眠或 WSL 未启动等价为目录为空。

## 管理边界

可操作 Skill 必须是已登记 Agent 根目录或相邻 `<root>.disabled` 的直接子目录。`WindowsFileSystem::ensure_direct_child()` 同时拒绝：

- 管理根之外的路径。
- `.system` Skill。
- 没有有效父目录的路径。

不要仅依赖字符串前缀判断父子关系。当前实现优先 canonicalize，无法 canonicalize 时使用规范化路径比较；Windows 比较忽略大小写。

## 复制、移动与删除

### 复制

- 源必须是目录且包含 `SKILL.md`。
- 目标已存在时返回 conflict，不覆盖。
- 递归过程中拒绝 symlink/junction。

### 移动

- 优先 `fs::rename()`。
- 跨卷失败时执行 copy -> 验证目标 `SKILL.md` -> delete source。
- 复制校验或源删除失败时清理目标作为补偿。

### 删除

- 不存在路径视为幂等成功。
- 必须是普通目录、包含 `SKILL.md`。
- 删除前递归拒绝 symlink/junction。
- 必须先通过 Agent 管理边界校验。

不得新增 `remove_dir_all()` 快捷路径绕过这些 adapter 规则。

## 测试依据

- `infra/filesystem.rs::normalizes_known_windows_shapes`
- `infra/filesystem.rs::moves_skill_between_sibling_roots`
- `infra/scanner.rs::offline_sync_does_not_delete_index`
- `infra/scanner.rs::refuses_delete_outside_registered_roots`
- `infra/scanner.rs::copies_skill_to_another_agent_and_indexes_it`
- Windows 条件下的真实 WSL UNC fixture 测试
- `infra/db.rs::migrates_real_legacy_database_copy_when_configured`
- `infra/db.rs::updating_agent_path_clears_only_the_old_index`

涉及路径或持久化的改动必须选择相应回归，并覆盖失败/离线分支，而不仅是 happy path。

## Scenario：修改 Agent Skills 根路径

### 1. Scope / Trigger

修改路径输入、`update_agent_path`、Agent 唯一性、索引清理或保存后同步行为时使用。该流程横跨 command、路径 adapter、SQLite transaction、扫描器和前端提示。

### 2. Signatures

```rust
pub fn update_agent_path(
    &self,
    id: i64,
    path: &Path,
) -> AppResult<Agent>
```

```rust
pub fn sync_agent(&self, agent_id: i64) -> AppResult<SyncResult>
```

前端入口是 `api.updateAgentPath(id, skillsPath)`，成功后显式调用 `api.syncAgent(id)`。

### 3. Contracts

- 持久化路径使用 `WindowsFileSystem::storage_path()` 的 `/` 分隔稳定形式。
- `agents.skills_path` 保持唯一；路径更新同时把 `last_synced_at` 设为 null。
- transaction 只删除该 Agent 的旧 `skills` 索引。
- 旧物理目录不移动、不删除。
- 新路径离线仍允许保存；后续 `sync_agent` 返回 `offline: true` 并保留明确状态。

### 4. Validation & Error Matrix

| 条件 | 结果 | 数据/文件不变量 |
|---|---|---|
| 空路径 | `invalid_input` | DB 不变 |
| 路径含 ParentDir (`..`) | `invalid_input` | DB 不变 |
| Agent ID 不存在 | `not_found` | DB 不变 |
| 路径与当前值大小写等价 | 返回当前 Agent | 不清索引、不动文件 |
| 路径被其他 Agent 占用 | `conflict`，transaction 回滚 | 原路径和索引不变 |
| 新路径离线 | update 成功；sync 返回 offline | 旧目录不动，新 Agent 索引为空或保留后续同步语义 |
| 在线路径扫描失败 | 稳定 IO/DB 错误 | 不执行越界文件操作 |

### 5. Good / Base / Bad Cases

- **Good**：从本地目录改到在线 WSL UNC，旧索引事务清理，新目录扫描后产生新索引。
- **Base**：保存离线网络路径，Agent 显示 offline，恢复后可再次同步。
- **Bad**：新路径与另一 Agent 冲突；更新被拒绝，原 Agent 继续指向旧目录。

### 6. Tests Required

- 断言 `update_agent_path()` 只删除目标 Agent 的索引。
- 断言旧目录及其中 `SKILL.md` 仍存在。
- 断言同步新目录后只出现新 Skill。
- 断言 offline 同步 `removed == 0`。
- Windows 条件验证 UNC/WSL UNC；不得使用真实用户数据目录。

### 7. Wrong vs Correct

#### Wrong

```rust
// 路径更新时移动或删除旧目录，把配置变更变成破坏性文件操作
fs::remove_dir_all(current.skills_path)?;
```

#### Correct

```rust
let transaction = conn.transaction()?;
transaction.execute(
    "UPDATE agents SET skills_path=?1,last_synced_at=NULL WHERE id=?2",
    params![stored, id],
)?;
transaction.execute("DELETE FROM skills WHERE agent_id=?1", [id])?;
transaction.commit()?;
```

文件目录保持原样，后续由显式 `sync_agent` 扫描新路径。

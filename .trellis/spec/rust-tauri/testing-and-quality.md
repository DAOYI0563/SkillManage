# Rust / Tauri 测试与质量门禁

## 测试布局

当前测试与被测模块同文件放在 `#[cfg(test)] mod tests` 中，便于访问私有 helper：

- `domain/skill.rs`：frontmatter 与 fallback。
- `infra/filesystem.rs`：Windows/WSL 路径形态与移动。
- `infra/scanner.rs`：扫描、offline、管理边界、复制、真实 WSL fixture。
- `infra/db.rs`：schema、真实旧库迁移、路径更新事务。
- `infra/config.rs`：默认配置。
- `infra/llm.rs`：URL、JSON 清洗和显式真实请求。

新增测试优先放在行为所有者旁边；跨模块集成测试只有在需要 public API/完整 runtime 边界时才单独建立 `tests/`。

## 默认测试原则

- 使用 `tempfile::tempdir()` 隔离 SQLite 和文件系统。
- fixture 不包含真实用户名、私人路径、API key 或私人 Skill 内容。
- domain/application 测试不访问真实外部服务。
- 默认 `cargo test` 不依赖 Windows Credential Manager、真实网络、真实用户数据库或正在运行的 WSL。
- 测试必须验证有意义的结果和副作用，不能只执行不 panic。
- 失败分支与补偿行为必须有断言，例如 offline 不清库、越界删除保留目录。

## Windows 条件测试

需要真实 Windows 能力时使用：

- `#[cfg(windows)]` 限制 target。
- 环境变量显式提供 fixture 根或旧数据库副本。
- 缺少变量时安全跳过，不猜测本机路径。
- 所有写入使用临时/专用 fixture，不触碰真实 `%LOCALAPPDATA%/SkillManage` 数据。

现有变量包括 `SKILLMANAGE_WSL_FIXTURE_ROOT`、`SKILLMANAGE_LEGACY_DB`、`SKILLMANAGE_REAL_LLM_ROOT`、`SKILLMANAGE_REAL_LLM_ENV`。

## 必跑门禁

Windows 完整 Rust 检查由 `scripts/check-rust-windows.cmd` 执行：

```text
cargo fmt --manifest-path src-tauri\Cargo.toml --check
cargo check --manifest-path src-tauri\Cargo.toml
cargo clippy --manifest-path src-tauri\Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri\Cargo.toml
```

跨层或发布修改还要运行：

```text
npm --prefix frontend run typecheck
npm --prefix frontend run build
```

Release、NSIS、MSI、portable、启动时间和内存只能在真实 Windows 构建上验收；WSL 中的 Linux target 不能替代 Windows MSVC 结果。

## Windows 发布构建合同

### 1. Scope / Trigger

- 发布版本升级、`tauri.conf.json`/Cargo/npm 清单变更或执行 `scripts/build-windows.ps1` 时适用。
- 同一 NTFS 工作区在 WSL 与 Windows 间复用 `node_modules` 时必须执行 Windows 前端预检；npm 的平台可选依赖只会按安装时的平台落盘。

### 2. Signatures

```text
scripts/build-windows.ps1
  version input: src-tauri/tauri.conf.json -> version
  output dir: artifacts/SkillManage-<version>/

scripts/check-rust-windows.cmd
  cargo fmt -> check -> clippy -D warnings -> test
```

### 3. Contracts

- `src-tauri/tauri.conf.json` 的 `version` 是发布目录和安装器文件名的事实来源；脚本不得硬编码具体版本。
- `package.json`、`package-lock.json`、`frontend/package.json`、`frontend/package-lock.json`、`src-tauri/Cargo.toml` 与自身 `Cargo.lock` package entry 必须同步到同一版本。
- 成功发布目录精确包含 `SkillManage.exe`、NSIS、MSI、portable ZIP 和 `SHA256SUMS.txt`；清单以文件名稳定排序并使用 ASCII 文本。
- Tauri release、NSIS 和 MSI 必须由 Windows Node、Windows Rust MSVC 与 Visual Studio C++ Build Tools 生成。若依赖最初由 WSL npm 安装，先在 Windows 侧按现有 lockfile 执行 `npm --prefix frontend install --include=optional`，再运行 Windows Vite build；不得通过删除或重建 lockfile 掩盖平台绑定缺失。

### 4. Validation & Error Matrix

| 条件 | 处理 |
|---|---|
| `tauri.conf.json` 缺少版本 | 发布脚本立即失败，不创建版本目录 |
| npm/Cargo/Tauri 版本不一致 | 构建前停止并同步清单与 lockfile |
| Windows Vite 报 native optional binding 缺失 | 用 Windows npm 按 lockfile 补齐 optional dependencies，再单独复测前端 build |
| fmt/check/clippy/test 任一失败 | 不执行 Tauri bundling，不复制 artifacts |
| 产物集合、内部版本或 SHA-256 不匹配 | 拒绝该发布目录并重新构建 |

### 5. Good / Base / Bad Cases

- Good：版本清单一致，Windows 前端 build 与全部 Rust tests 通过，EXE/NSIS/MSI/ZIP 版本和哈希全部匹配。
- Base：共享 `node_modules` 同时保留 Linux 与 Windows 原生绑定，两端各自 build 均可运行。
- Bad：只在 WSL 执行 npm install 后直接调用 Windows Tauri build；Rolldown 等依赖可能只有 Linux binding，Windows build 会在 `beforeBuildCommand` 失败。

### 6. Tests Required

- Windows 执行 `npm --prefix frontend run build`，断言没有 native binding 加载错误。
- Windows 执行 `scripts/check-rust-windows.cmd` 与 `scripts/build-windows.ps1`，断言退出码为 0。
- 断言发布目录只有五个预期文件，`sha256sum -c SHA256SUMS.txt` 全部通过，portable ZIP 可完整解压。
- 读取 EXE/NSIS `FileVersion`、MSI `ProductVersion`，断言均等于 Tauri version；在无既有进程时启动 portable EXE，断言主窗口出现且响应正常，只关闭本次 PID。

### 7. Wrong vs Correct

```powershell
# Wrong: 版本散落在脚本中，且只凭 WSL build 宣称 Windows 发布通过。
$out = 'artifacts\SkillManage-0.3.0'

# Correct: 从 Tauri 配置派生产物名，并在真实 Windows 工具链中验收。
$version = (Get-Content 'src-tauri\tauri.conf.json' -Raw | ConvertFrom-Json).version
$out = "artifacts\SkillManage-$version"
```

## 按改动选择回归

| 改动 | 最低验证 |
|---|---|
| contract / command / error | Rust test + 前端 typecheck/build + command 注册核对 |
| SQLite migration | 空库 + 旧 schema/真实副本 + backup 断言 |
| 路径/扫描/删除 | tempdir 单测 + Windows/UNC/WSL/离线相关回归 |
| Config/Credential | 默认/旧配置测试；Windows 凭据只用隔离验证 |
| LLM 清洗 | mock/纯函数测试；真实网络仅显式脚本 |
| Job 状态 | 并发上限、取消、部分失败、终态和事件 contract |
| 打包/依赖 | Windows check、Tauri build、安装/portable 冒烟与安全审计 |

## S.U.P.E.R 自查

- [ ] 新文件和函数各有单一职责。
- [ ] 无新增循环依赖或内层反向依赖外层。
- [ ] 跨模块 I/O 有可序列化 contract 或明确 port。
- [ ] 无硬编码用户名、路径、URL、key 或本机环境。
- [ ] 替换 SQLite/文件系统/LLM/UI 不需要修改无关层。
- [ ] 阻塞 I/O 没有运行在 async executor 主路径。
- [ ] 并发有界，取消和退出清理明确。
- [ ] 日志、错误和 fixture 无敏感信息。
- [ ] 相关测试和门禁全部通过。

## 评审禁区

- 用 `unwrap()` / `expect()` 处理用户输入或运行时 I/O；进程启动的不可恢复初始化是少数例外。
- 在 command 或 domain 中直接写 SQL。
- 绕过 `WindowsFileSystem` 执行破坏性 `remove_dir_all()`。
- 默认测试发真实 LLM 请求或读取真实数据库。
- 用 Linux/WSL 通过结果宣称 Windows installer 或路径兼容已验证。
- 因现有代码存在具体 infra 耦合，就在新 application 模块继续复制同样模式。

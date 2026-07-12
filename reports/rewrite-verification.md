# SkillManage 0.2 Rust/Tauri 重写验证报告

## 结论

Windows-only 新应用已完成。运行时不依赖 Python、FastAPI、PySide6 或 QtWebEngine，功能通过 Tauri IPC 直接调用 Rust 核心。

## 构建验证

- Frontend TypeScript：通过 `tsc --noEmit`
- Frontend production build：通过
- Rust `cargo check`：通过
- Rust `cargo clippy --all-targets -- -D warnings`：通过
- Rust Windows tests：16 passed
- Tauri Release：通过
- NSIS：构建并静默安装验证通过
- MSI：构建通过
- Portable executable：启动验证通过

## 行为覆盖

- `SKILL.md` frontmatter 与 fallback 解析
- SQLite 0.1 数据库副本迁移及自动备份
- Windows、UNC 和 WSL UNC 路径形态
- 真实 `\\wsl.localhost\Ubuntu\...` 路径扫描、inactive/active 双向移动
- 离线路径保留索引
- 管理边界之外的删除拒绝
- active/inactive 物理目录状态
- OpenAI-compatible URL 与 JSON 清洗
- 真实 LLM fixture 分析成功
- 系统设置可修改每个 Agent 的 Skills 根目录；更新时事务清理旧索引且不移动/删除旧目录文件
- 新路径支持 Windows、UNC、WSL UNC 与任意 Windows 可访问路径；离线时允许保存并保留明确状态

## 0.2.1 最终验证

- 前端 TypeScript typecheck：通过
- Vite production build：通过
- Rust check/clippy：通过
- Rust Windows tests：16 passed
- 前端/Rust IPC：17/17 对齐
- Windows x64 EXE、portable ZIP、NSIS、MSI：构建通过
- 隔离 `LOCALAPPDATA` 启动：窗口句柄有效，工作集 29.3 MB
- 产物目录：`artifacts/SkillManage-0.2.1/`

## 资源实测

测试环境：Windows x64 Release，系统 WebView2 Runtime。

| 指标 | 结果 |
|---|---:|
| 主程序 | 14.60 MB |
| Portable ZIP | 约 5.17 MB |
| NSIS 安装包 | 约 3.86 MB |
| MSI | 约 5.45 MB |
| 冷启动到窗口（3 次） | 812 / 955 / 743 ms |
| 启动后工作集（3 次） | 24.9 / 24.5 / 24.6 MB |
| 安装版启动工作集 | 29.5 MB |

原 PySide6 分发目录约 684 MB，新的 portable ZIP 约 5.17 MB。

## 数据保护

- 在真实旧版 LocalAppData 数据库上启动前额外创建了手动备份。
- Rust migration 又生成独立的 `skillmanage.db.backup-<timestamp>`。
- 测试用运行目录均与真实数据隔离。

## 依赖安全

- Root npm production audit：0 vulnerabilities
- Frontend npm production audit：0 vulnerabilities
- RustSec：0 vulnerabilities
- `Cargo.lock` 中的 GTK3/unic 系列 warning 来自 Tauri 的非 Windows target 依赖；Windows MSVC 构建不编译这些 Linux GTK 组件。
- 已将 `plist` 升级至 1.10.0、`quick-xml` 升级至 0.41.0、`time` 升级至 0.3.53，消除 RustSec 高/中危项。

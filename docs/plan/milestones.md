# SkillManage Rust/Tauri 重写里程碑

| # | 里程碑 | 阶段 | 完成标准 | 状态 |
|---|---|---|---|---|
| M1 | 可构建骨架与冻结契约 | Phase 1 | Tauri Windows 壳可启动；contracts、fixtures、验证命令完成 | Complete |
| M2 | 数据兼容核心 | Phase 2 | 旧 SQLite 可备份/迁移；Windows/UNC/WSL 路径和离线语义通过测试 | Complete |
| M3 | 安全 Skill 引擎 | Phase 3 | 扫描、切换、复制、删除与旧版兼容且通过越界安全测试 | Complete |
| M4 | 完整 LLM 能力 | Phase 4 | Credential Manager、单项/批量分析、取消和进度事件完成 | Complete |
| M5 | 功能完整桌面 Beta | Phase 5 | React 全部改接 Tauri，现有功能一致，关键 E2E 流程通过 | Complete |
| M6 | Windows 正式版 | Phase 6 | 升级/回滚、安全、体积、内存、启动指标验收，旧栈退役 | Complete |

## 发布门

- M2 前禁止实现破坏性文件写操作。
- M3 前禁止让 Rust 版本操作用户真实 Skill 目录。
- M5 前旧版仍为默认可用版本。
- M6 全量通过前禁止删除 Python/Qt 对照实现。

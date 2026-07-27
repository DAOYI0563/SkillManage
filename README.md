# SkillManage 0.3

Windows 本地 Agent Skill 管理器。新版使用 **Tauri 2 + Rust + React/TypeScript**，不再运行 Python、FastAPI、Uvicorn、PySide6 或本地 HTTP 服务。

## 获取与运行

源码仓库不跟踪安装包、可执行文件或其他构建产物。正式二进制应在完成独立的构建来源与隐私审计后，通过 [GitHub Releases](https://github.com/DaoyiWeiwo/SkillManage/releases) 分发；当前源码发布不包含二进制附件。

在 Windows 本地执行正式构建后，以下文件会生成到 `artifacts/SkillManage-0.3.0/`。该目录已被 `.gitignore` 排除：

| 文件 | 用途 |
|---|---|
| `SkillManage_0.3.0_x64-setup.exe` | 推荐的 Windows 安装程序 |
| `SkillManage_0.3.0_x64_en-US.msi` | MSI 安装包 |
| `SkillManage_0.3.0_x64-portable.zip` | 绿色便携版 |
| `SkillManage.exe` | 单文件主程序 |
| `SHA256SUMS.txt` | SHA-256 校验值 |

完成本地构建后可直接启动：

```bat
start-windows.bat
```

应用依赖 Windows WebView2 Runtime；Windows 10/11 通常已预装，安装器缺失时会自动下载 bootstrapper。

## 功能

- 管理 Codex、Claude、OpenCode 以及用户自定义 Agent 的 Skill 根目录。
- 在“系统设置”中修改每个 Agent 的 Skills 根目录，保存后自动清理旧索引并扫描新路径，不删除旧目录文件。
- 支持 Windows 本地路径、盘符路径、网络盘、UNC 路径和 WSL UNC 路径。
- 路径暂时不可访问时显示“路径离线”，保留 SQLite 索引，不误判为已删除。
- 同时扫描 `<root>` 与相邻的 `<root>.disabled`。
- 点击 Skill 卡片可在不离开当前列表的情况下查看双语摘要、标签、描述以及各 Agent 的安装状态和路径；复选框独立用于批量操作。
- 点击 Agent 图标可启用/停用 Skill，并真实移动目录。
- 将 Skill 安全复制到其他 Agent。
- 删除前展示精确目录，并限制删除范围为已登记 Agent 根目录的直接 Skill 子目录。
- OpenAI-compatible LLM 单项/批量分析、并发控制、进度显示与取消。
- API key 存入 Windows Credential Manager，普通配置存入本地 JSON。

## 本地数据与升级

默认数据目录：

```text
%LOCALAPPDATA%\SkillManage\
├── data\skillmanage.db
└── settings.json
```

新版兼容 0.1 版 SQLite schema。首次迁移前自动生成：

```text
skillmanage.db.backup-<timestamp>
```

如果旧版本存在 `%LOCALAPPDATA%\SkillManage\.env`，首次启动会导入 LLM 配置，并把 API key 迁移到 Windows Credential Manager。

## 开发环境

- Windows 10/11 x64
- Node.js 20+
- Rust stable MSVC
- Visual Studio C++ Build Tools / Windows SDK

首次安装依赖：

```bat
npm install
npm --prefix frontend install
```

开发模式：

```bat
start-windows-dev.bat
```

完整检查：

```bat
scripts\check-rust-windows.cmd
npm --prefix frontend run typecheck
npm --prefix frontend run build
```

正式构建：

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1
```

## 项目结构

```text
frontend/src/
  api.ts                 # 唯一 Tauri IPC 适配层
  skill-groups.ts        # Skill 聚合与展示模型
  components/ModalDialog.tsx
  components/SkillCard.tsx
  components/SkillDetailDialog.tsx
  main.tsx
src-tauri/src/
  contracts/             # 可序列化 IPC contracts
  domain/                # 无基础设施依赖的核心规则
  application/           # 后台任务编排
  ports/                 # 文件系统与凭据接口
  infra/                 # SQLite、Windows 路径、扫描、LLM、配置
  commands/              # 薄 Tauri command 层
artifacts/               # 本地 Windows 构建产物，不进入 Git
legacy/python/           # 仅供迁移对照的旧 Python/Qt 实现
```

## 安全边界

- `.system` Skill 不参与管理。
- 不允许通过 `..` 添加 Agent 根目录。
- 移动、复制和删除拒绝符号链接/junction 越界。
- 跨卷移动使用 `copy -> verify -> delete`。
- Agent 路径离线时不删除数据库记录。
- 日志和 SQLite 不保存 LLM API key。

## 验证状态

详见 `reports/rewrite-verification.md`。

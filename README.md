# drcom-nsh

基于 **Longbridge NSH (`0.11.0`)** 的 DrCom 校园网助手跨平台双进程客户端。

## 架构概览（双进程 Rebuild-on-Open）

为了在保持原生 UI 体验的同时将常驻托盘内存控制在最低水平，本项目采用 **双进程 Rebuild-on-Open** 架构：

```text
┌─────────────────────────────────────────┐       127.0.0.1:0 JSON-lines IPC       ┌──────────────────────────────────────┐
│  drcom-nsh (drcom-nsh-host)             │◄──────────────────────────────────────►│  drcom-nsh-ui (Pure-Rust NSH 0.11.0) │
│  • 常驻极轻量、无 GPU / 无 UI 框架       │  256-bit OS 随机令牌 + 常量时间校验      │  • 按需拉起（Rebuild-on-Open）        │
│  • drcom-service 会话 / 保活 / 自动更新  │  ClientFrame / ServerFrame (≤ 1 MiB)  │  • MD3 Expressive 原生界面            │
│  • 系统托盘 (windows-sys) & 单实例唤醒   │  FocusWindow / CloseWindow / Exit     │  • 关到托盘直接退出，100% 回收 RAM     │
└─────────────────────────────────────────┘                                        └──────────────────────────────────────┘
```

1. **`drcom-nsh-host`（产物 `drcom-nsh`）**：常驻极轻量无 GPU 宿主进程，负责 `drcom-service` 会话与保活、系统托盘、单实例唤醒、自动更新，以及按需拉起/回收 UI 子进程。
2. **`drcom-nsh-ui`（产物 `drcom-nsh-ui`）**：纯 Rust Longbridge NSH `0.11.0` 前端，遵循 Material 3 Expressive（MD3E）视觉体系；窗口关闭到托盘时直接退出进程，由操作系统 100% 回收渲染与 UI 内存。
3. **`drcom-nsh-proto`**：宿主与 UI 之间的本地强类型 JSON-lines IPC 协议（1 MiB 行长上限、256-bit 会话令牌与常量时间校验、`Debug` 脱敏）。

后端核心（`drcom-core`、`drcom-service`、`drcom-ipc`、`drcom-update`）直接通过 Cargo git 依赖复用 [`drcom-rs`](https://github.com/ZincGluxx/drcom-rs)（锁定至 `98315d8477829bd22f8c82a99746d74ef2ef0788`）。

## 实测体积与内存基准（Windows x64 Release）

以下数据来自本机 `cargo build --release --workspace --bins`（`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = true`）及 `DRCOM_NSH_ISOLATED=1` 实机双进程测试：

### 产物大小与 PE 依赖

| 二进制 | Release 体积 | GPU / UI 动态库导入 |
| --- | --- | --- |
| `drcom-nsh.exe` | **1.64 MiB**（1,717,760 B） | **0 个**（不含 `d3d11.dll`、`d2d1.dll`、`dwrite.dll`、`dxgi.dll`、`dcomp.dll` 等） |
| `drcom-nsh-ui.exe` | **16.62 MiB**（17,427,456 B） | 仅按需 UI 子进程加载 `d3d11` / `d2d1` / `dwrite` / `dxgi` / `dcomp` 等 |

### Rebuild-on-Open 与内存回收实测

| 阶段 | `drcom-nsh.exe`（常驻宿主） | `drcom-nsh-ui.exe`（按需 UI） | 验证结果 |
| --- | --- | --- | --- |
| 仅托盘常驻（`--tray --isolated`, +3s） | **1.96 MiB** Priv / 9.96 MiB WS | 未运行（0 进程） | 达标（极轻量 1–4 MiB 目标） |
| 首次单实例唤醒（`--isolated`, +2s） | **2.11 MiB** Priv / 10.38 MiB WS | PID 29708：**60.36 MiB** Priv / 58.54 MiB WS | 窗口正常响应（`Responding=True`） |
| 关闭窗口到托盘（`CloseMainWindow()`, +2s） | **2.06 MiB** Priv / 10.36 MiB WS | PID 29708：**已完全退出** | OS 100% 回收 UI/GPU 内存 |
| 二次单实例唤醒（`--isolated`, +2s） | **2.09 MiB** Priv / 10.41 MiB WS | PID 22448：**57.54 MiB** Priv / 52.11 MiB WS | 新 PID 启动，确认 Rebuild-on-Open |
| 发送退出事件（`Local\DrComNsh-Quit-<pid>`） | **已退出**（ExitCode 0） | PID 22448：**已退出** | 残留进程数：**0** |

## MD3 Expressive 设计规范

UI 严格遵循 [`docs/md3e-design-audit.md`](docs/md3e-design-audit.md) 中的规范（6 套预设配色、自定义 HEX/RGB 实时预览、WCAG 对比度自检 ≥ 4.5:1、全部 3 个主标签页、静态 IPv4 编辑器、外观编辑器、欠费/确认弹窗及两步清除密码）。

> **说明**：本次设计审计期间 Pencil MCP 桌面端处于离线状态，未读取 `.pen` 加密源文件；审计规范基于 `drcom-rs` 已发布的 MD3E 实机截图及全部 Slint 源码整理生成。

## 构建、测试与运行

```bash
# 格式、静态检查与全工作区测试（25/25）
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Release 构建（默认动态 CRT）
cargo build --release --workspace --bins

# 运行（隔离演示模式，不触碰真实系统配置与网络）
./target/release/drcom-nsh --tray --isolated   # 仅启动托盘宿主
./target/release/drcom-nsh --isolated          # 单实例唤醒并拉起 drcom-nsh-ui
./target/release/drcom-nsh-ui --preview        # 独立预览 UI（无宿主）
```

### Windows 静态 CRT 构建说明

默认 Release 构建依赖 `VCRUNTIME140.dll` / `api-ms-win-crt-*.dll`。如需打包免 VC++ 运行库分发的独立 Windows 可执行文件，可使用：

```powershell
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo build --release --workspace --bins
```

> 注：本仓库当前仅在默认动态 CRT 下完成了完整 Release 基准验证；若面向最终用户发布 Windows 免运行库包，请先单独验证 `+crt-static` 产物（上游 NSH `0.11.0` spike 中 `+crt-static` 已证实可正常编译链接）。

### 离线 / 受限网络本地开发覆盖

仓库提交的 `Cargo.toml` 始终指向 `https://github.com/ZincGluxx/drcom-rs.git`。若在受限网络或离线环境中与同级 `../drcom-rs` 仓库联调，可创建已被 `.gitignore` 忽略的 `.cargo/config.toml`：

```toml
[patch."https://github.com/ZincGluxx/drcom-rs.git"]
drcom-core = { path = "../drcom-rs/crates/drcom-core" }
drcom-service = { path = "../drcom-rs/crates/drcom-service" }
drcom-ipc = { path = "../drcom-rs/crates/drcom-ipc" }
drcom-update = { path = "../drcom-rs/crates/drcom-update" }
```

## 许可证

本项目基于 [GNU AGPL-3.0-or-later](LICENSE) 授权；第三方与上游归属见 [NOTICE](NOTICE) 与 [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)。

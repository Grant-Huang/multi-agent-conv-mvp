# W1 D1 真·全新 macOS 用户账号冷启动 — 2026-12-03

| 项 | 值 |
|---|---|
| Issue | #424（D1 收尾项）；执行卡 #571（第 10 线执行，第 6 线收口入库） |
| 口径 | **全新 macOS 用户账号**（临时账号 `an-d1`，uid 502，测毕已删） |
| commit | `master` @ `21c6aae`（全新 clone） |
| 模型 | 复用宿主 llama.cpp `:8200`（35B），仅按 README 把样例地址 8098 改为 8200 |
| 结论 | **桌面问答通过**：「只回答一个词：就绪」→ 界面回复「就绪」（`conversation.turn` action=respond，elapsed_ms=7861） |

## 步骤与耗时（只看 README 与 docs/manual）

| 步骤 | 耗时 | 结果 |
|---|---|---|
| `sysadminctl -addUser an-d1` | 3s | 账号建成（创建日志有 -14120，主目录需 `createhomedir` 补） |
| 补装 Node 22.22.0（官网包装到该用户家目录） | 4s | 文档只写「Node 20+」，无安装命令（卡点 F1） |
| 补装 rustup stable 1.100.1 | 9s | 文档只写「Rust 1.80+」，无安装命令（卡点 F1）；进仓库后按 `rust-toolchain.toml` 对齐 1.100.0 |
| `git clone` master | 3s | `21c6aae` |
| 按 README 改模型地址 8098→8200 | <1s | 通过 |
| `cd web && npm install && npm run build` | 5s | 通过（npm 警告 jsdom 要求 Node `^22.22.2`，当前 22.22.0） |
| 冷 `cargo run --release` 到健康检查 200 | **419s** | 通过 |
| 桌面问答 | 8s | 「就绪」 |

## 卡点与修复

- **F1**：README/手册无 Rust、Node 安装命令 → 已在证据同分支补（README 前置行 + 手册安装与启动节，指向 rustup / nodejs.org，并说明 `rust-toolchain.toml` 自动对齐）。
- **F2**：手册「安装与启动」启动命令漏 `config.toml` 参数 → 已补（`cargo run --release --bin agentnexus config.toml`）。
- **F3（产品级，另开 [待归属]）**：`test_fixtures` 默认关闭的全新环境，首次打开桌面即见 SMT-03 任务与「产线联锁」未读提醒。定位：`crates/runtime/src/store.rs` 的 `ensure_desktop_evidence_fixtures`（SMT-03 证据 + alice/carol 授权种子）在 `list/get/search/has_active_evidence_grant` 四个证据读接口**无条件懒播种**；`[desktop] test_fixtures` 开关只门控 HTTP 夹具路由（resume/fixture/*），不门控数据。与 H4「夹具不得在生产可达」的口径存在张力。

## 测量限制

- `sudo -u` 执行继承了管理员 PATH；编译实际用 `/Users/an-d1/.cargo`、`/Users/an-d1/.rustup`。
- 健康检查里看到宿主已装的 Claude / OpenCode / Cursor 为 PATH 继承，非新账号自装。

## 清理

服务已停、8787 释放；`/Users/an-d1` 与口令文件已删；账号记录删除需交互 sudo（`sysadminctl -deleteUser` 返回 -14120），由用户在本机终端完成（2026-12-03 23:16 MST 复核 `id an-d1` 不存在）。

## 与 #424 其余项的关系

至此 D1～D9 全部完成（干净树口径 #524、Linux 容器口径 #565、**全新账号口径即本证据**）；**仅剩 Windows 多平台**（无环境，如实标注）。#424 保持 OPEN 至 Windows 有环境或明确改范围。

未改 `crates/`、`web/src/`。

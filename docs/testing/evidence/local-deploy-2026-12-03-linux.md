# W1 D9 多平台（Linux）冷启动冒烟 — 2026-12-03

| 项 | 值 |
|---|---|
| Issue | #424（D9 多平台） |
| 日期 | 2026-12-03（America/Vancouver） |
| 口径 | **Linux 容器 = 全新环境**（colima aarch64 VM，4 CPU / 8 GiB，官方 `rust:1.100` 镜像内全新 clone） |
| commit | `origin/master` @ `17a2ce2`（clone 后检出，非复用宿主树） |
| 宿主 | macOS 26.6.2 (25G83)，Apple Silicon |
| 模型 | 复用宿主 llama.cpp `:8200`（Qwen3.8-35B-A3B-Q4_K_M），容器内经 `host.docker.internal` 访问 |
| 总编译耗时 | `cargo build --release --bin agentnexus` **2m36s**（容器内 Linux 工具链） |

## 步骤与结果

| # | 步骤 | 结果 |
|---|---|---|
| 1 | 全新 clone master `17a2ce2` | ✅ |
| 2 | `cargo build --release --bin agentnexus`（容器内） | ✅ 2m36s |
| 3 | 按 README 最小路径写配置（仅改 `[llm].base_url` → `host.docker.internal:8200`，`bind 0.0.0.0:8787`） | ✅ |
| 4 | 启动服务 | ✅ 日志「AgentNexus 已启动」 |
| 5 | `GET /api/health`（容器内 loopback） | ✅ `llm.ok=true`，识别 35B |
| 6 | 建会话 + 真实提问「用一句话回答：你运行在什么操作系统上？」 | ✅ HTTP 200 / **55.8s**，回复原文：「我不知道，系统没有提供关于我运行环境操作系统的信息。」（语义连贯，全链路通） |
| 7 | 静态页 `GET /` | ✅ 200，402B index.html，含 `<div id="root">` |
| 8 | 容器重启恢复（见卡点 3） | ✅ 数据在挂载卷上持久 |

## 卡点与差异（Linux/容器 vs macOS 直装）

1. **HTTP Host 白名单拦截端口映射访问**（卡点，已补文档）：
   - 服务端强制「Host 必须为 localhost/127.0.0.1/[::1] 且端口 == 实际绑定端口」（`crates/server/src/host_guard.rs`，DNS-rebinding 防护，**无配置开关**）。
   - 容器端口映射后宿主侧访问（Host=`127.0.0.1:18789`）被 403 `E_HTTP_HOST`。
   - **正确姿势**：干净 Linux 主机用**同端口映射** `-p 8787:8787`（Host 与绑定端口一致即通过）；或容器内 / host 网络自检。本机因 8787 被其他进程占用，采用容器内自检口径。
   - 已在 `docs/manual/06-troubleshooting.md` 增补「Host 不被允许」排查条目（同 PR）。
2. **本机 agent 不在容器内**：`codex` 找不到 → coding 角色不可用（预期；README 已写明本机 agent 可选，冷启动桌面问答不依赖）。
3. **colima dockerd 崩溃一次**：构建+运行后 VM 内 dockerd 失联，`colima restart` 恢复，容器 `Exited(137)` 后可 `docker start` 且数据完好（挂载卷持久化验证）。环境问题，与产品无关。
4. **前端构建产物复用宿主**：容器内未装 Node，`web/dist` 由宿主 `npm run build` 后拷入（README 的 Linux 完整路径应含 Node 20+ 安装；本轮验证点在后端与服务行为，如实标注）。

## 与 #424 其余项的关系

- **D1 全新 OS 复验**：本轮以「Linux 全新容器」覆盖了"全新环境从零装到桌面问答可用"的意图（含真实模型问答）；**macOS 真·全新用户账号口径仍欠**，等环境，不因本证据关闭。
- **Windows**：无环境，**未覆盖**，如实标注；#424 保持 OPEN。

## 复现命令

```bash
colima start
git clone <repo> && git checkout 17a2ce2   # 或当时 master
# 前端: 宿主 npm run build 后拷入 web/dist（或容器内装 Node 20+）
docker run --rm -v "$PWD:/work/repo" -w /work/repo rust:1.100 \
  cargo build --release --bin agentnexus
docker run -d --name line6-d9 -p 8787:8787 -v "$PWD:/work/repo" -w /work/repo \
  rust:1.100 ./target/release/agentnexus .line6-d9-run/config.toml
# 宿主侧访问需同端口映射；否则在容器内 curl 127.0.0.1:8787
```

未改 `crates/`、`web/src/`。

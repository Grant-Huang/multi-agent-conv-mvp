# #486（契约 K5 / 迁移清单②）Agent 命令定位入目录

| 项目 | 内容 |
|---|---|
| 主线 | 第 5 线（agent 目录 / 连接器迁移） |
| 授权来源 | Issue #486（#398 迁移清单②，契约 connector.md §6）；acp.rs/util.rs 高风险，方案已贴 issue 并经用户批准（AskUserQuestion「批准，开工」，2026-12-04 会话）；第 4 线评审按 #398 协作约定随 PR 征集 |
| 决策依据 | 契约 K5「连接器注册进统一目录」与 §6 迁移清单②「目录注册带显式命令路径 / 安装探测（与 CatalogMeta 合并）」；§7②「先告警后拒绝」过渡口径（2026-11-27 K7 拍板） |
| 基线 | `origin/master`（建 worktree 时点），隔离 worktree `../line5-t486`（分支 `cursor/line5-t486-k5-cmd-loc`），独立 CARGO_TARGET_DIR |
| 日期 | 2026-12-04（America/Vancouver） |
| 用例 | RT-AGCAT-10（`docs/testing/cases/RT-AGCAT-10.yaml`，feature=agent-catalog） |

## 实现

- `CatalogMeta` 增 `command_candidates`（每预设显式命令候选，支持 `~`；opencode/hermes/pi/claude/codex-acp/cursor/zcode 七个预设逐个声明——把 util.rs 硬编码 `EXTRA_DIRS` 的全局猜测搬进目录声明式数据）。
- `catalog::resolve_in_catalog[_in]`：按命令名查预设候选、显式 home 注入，**不查宿主 PATH**。
- `util::resolve_command` 三级顺序：①显式路径（含 `~`，用户自定命令照旧）→ ②目录候选 → ③宿主 PATH（迁移期兜底，命中记 WARN `agent.command_from_path`，DESIGN 10.3 已登记；期满翻转拒绝随里程碑拍板）。`expand_tilde` / `resolve_command` 拆出 `_in` 纯函数变体（path/home 显式注入），测试零环境变量改动——避免与并行测试互踩（此前 env 测试曾与 acp/coding 测试在同一进程互踩，见下）。
- 调用点零改动（签名不变）：acp.rs / agent_catalog.rs / agent_config.rs / acp_discovery 的既有解析与探测自动走目录优先。

## Red（基线行为：PATH 优先，无目录候选语义）

一次性 env 测试（临时文件，未入库）在基线上断言「两处同名可执行应取目录候选」：

```
assertion `left == right` failed: K5：应取目录候选而非 PATH
  left:   Some(".../k5red-once/pathbin/hermes")        ← 基线实际返回（PATH 侧）
  right:  Some(".../k5red-once/home/.hermes/bin/hermes") ← K5 目标（目录候选侧）
```

（日志 `/tmp/t486-red.log`；基线 `resolve_command` 无目录候选概念，PATH 优先即违 K5「统一定位」的可观察行为差。）

## Green（完整实现）

```
cargo test -p an-agents → 11 个套件全部 ok（含 3 个新测试：
  catalog::tests::every_preset_has_command_candidates
  catalog::tests::resolve_in_catalog_hits_without_host_path   # home 显式注入，PATH 无从参与
  util::tests::resolve_command_prefers_catalog_over_path      # 两处同名取目录侧；候选未命中 PATH 兜底照常
）
cargo test -p an-server --test agent_catalog -p an-runtime --test acp_discovery → 9 + 5 全绿
python3 tools/ci/doc_lint.py → 0 条发现
```

## 过程记录（环境互踩）

曾用「测试内改 HOME/PATH 环境变量」的写法，与同进程并行的 acp / coding 测试互踩（两次运行挂的测试不同：`probe_session_new_cwd_is_canonical` / `rt_i325_01` / coding slot 测试）。改为 `_in` 纯函数注入后消除；既有 `acp_discovery.rs` Sandbox 模式不受影响。另：`rt_i325_01` / `probe_session_new_cwd_is_canonical` 需要 `cargo build -p an-server --bin an-mock-acp` 先行构建，缺失时报「缺少 an-mock-acp」非逻辑失败。

## 环境与超时/取消说明

- 不改变 probe / 启动的子进程生命周期（超时 / 进程组清理沿用 acp.rs 既有机制，本 PR 只改命令解析顺序）。

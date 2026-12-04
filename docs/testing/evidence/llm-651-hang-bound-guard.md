# #651（R-20261204）挂死服务端下正式调用的有界性核查与回归守卫

| 项目 | 内容 |
|---|---|
| 主线 | 第 5 线（模型服务接入，第 2 线转出） |
| 授权来源 | Issue #651（第 4 线 #648 评测发现，第 2 线归属转出）；处置经用户批准（AskUserQuestion「按证据关单」，2026-12-04 会话） |
| 结论 | **issue 根因描述在当前 master 上不成立**：挂死服务端（接受连接、收请求、永不响应）下，正式结构化调用（chat_json，即判断 / 路径路径）实测 **45.0s 按既有超时语义返回 E_LLM_TIMEOUT**，非无限等待 |
| 基线 | `origin/master` `8181f22b`，隔离 worktree `../line5-t651`（分支 `cursor/line5-t651-llm-timeout`） |
| 日期 | 2026-12-04（America/Vancouver） |
| 交付 | 回归守卫测试 `crates/llm/tests/hang_guard.rs`（无生产代码改动） |

## 复现证据

探针（与 #648 评测同款配置：`max_retries = 0`、`timeout_secs = 120`、Background 优先级默认链）：

```
挂死服务端（TCP accept + 读请求 + 永不响应）
chat_json elapsed = 45.002384959s; code = err:E_LLM_TIMEOUT
```

- 45s 上界来自 `Timeouts::defaults` 的首 token 档（policy.rs：连接 5s / 首 token 45s / 间隔 45s / total=timeout_secs），`lib.rs::stream_once` 对 `send()` 与每个流块都有 `timeout_at` 执行——issue 所称「正式调用未设置整体超时 / timeout_secs 无消费点」与当前实现不符（timeout_secs 经 `total` 参与首 token 期上界比较；首 token 档 45s 在默认参数下先于 120s 生效）。
- 评测看门狗日志（`/tmp/wd-routing-main.log`、`/tmp/wd-agents-main.log`）显示杀进程原因为「4 分钟无输出」——即多样本管线的**累积静默**（general 最多 6 步 × 每步 45s + 路由 / 判读调用），每个调用各自有界；`/tmp/eval-smoke-config.toml` 确认 `max_retries = 0`（无重试放大）。
- 附带发现（供后续语义决策，不在本 PR 范围）：首 token 之后若模型**持续**流出 token，生成总时长只受 token 间隔（45s）约束、无总时长上界（设计如此：`total` 只在首 token 前参与，避免切断合法长生成）。若要给生成期加硬上界，需同步调整默认值或引入显式配置档（会影响 >2 分钟的报告类生成），建议另立语义决策。

## 交付

- `crates/llm/tests/hang_guard.rs`：挂死服务端下 `chat_json` 必须按既有语义返回 `E_LLM_TIMEOUT`（外层 90s 护栏 + 60s 实测上界断言），守住「无响应挂死必有界」不变量。无生产代码改动。

## 验证证据

```
cargo test -p an-llm → 35 passed + hang_guard 1 passed（45.0s 返回 E_LLM_TIMEOUT）
cargo fmt --all -- --check → 通过
cargo clippy --locked --all-targets -- -D warnings → 0 error
```

## 环境与超时/取消说明

- 挂死服务为进程内 tokio TCP 桩；测试自身 90s 护栏，不会在 CI 挂死。

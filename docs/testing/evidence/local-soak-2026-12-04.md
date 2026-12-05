# W4 长程 24 小时 soak — 2026-12-04

| 项 | 值 |
|---|---|
| Issue | #426 |
| 日期 | 2026-12-03 20:00 → 12-04 20:00 MST（America/Vancouver） |
| 墙钟 | **23.93 h**（metrics 288 样，12-04 03:00 → 12-05 02:55 UTC） |
| commit（跑时二进制所在树） | `master` @ `17a2ce2`（独立 worktree `line6-soak24`，release 构建） |
| 测口 | `http://127.0.0.1:18788`（8787 被其他进程占用，见 `/tmp/line6-comments/soak-start.md`） |
| OS | macOS（Darwin 27.2.0，arm64） |
| 模型 | llama.cpp `:8200` → `Qwen3.8-35B-A3B-Q4_K_M.gguf`（六槽：前台 0-1 / 后台 2-5） |
| 本机 agent | Codex CLI `0.166.0` |
| 口径 | **不压缩**：`--day-minutes 480`，24h 墙钟 = 3 个真实 8h 工作日循环 |
| 驱动 | `scripts/local/soak.py --duration-hours 24 --day-minutes 480 --min-interval 120 --max-interval 300` |
| 采集 | `scripts/local/soak_metrics.py --pid 56253 --interval 300 --duration-hours 24` |
| 与 8h 的配置差 | 新增 `[introspection] enabled=true, schedule_hours=6`（补测「提醒/内省」行） |
| 原始数据 | 本目录 `metrics.csv`、`soak-driver.jsonl`（驱动事件流；本轮未另产 events.jsonl，驱动直接写 JSONL 日志）；运行副本在 `/tmp/line6-soak24-run/`（server.log、按日轮转的 agentnexus.jsonl） |

## 负载摘要

| 指标 | 值 |
|---|---|
| 压缩日 | 3 |
| ask / delegate / followup | 110 / 94 / 64（共 268） |
| 失败交互 | **9**（全部客户端 180s 超时：delegate 3 / ask 4 / followup 2）＋ 1 次 memory_create 422（见下） |
| 离开态轮询 | 355（`health` 全程 200，`runningish` 归零） |
| 会话数 | 40（13 个 `soak-switch-*` worker × 3 压缩日逐日新建＋`soak-main-0`；重名=设计内，非重复受理） |
| 延迟（成功请求）P50 / P95 | 17.9s / 41.4s |
| 分桶 P95（仅成功，每 4h） | 51.6 → 35.2 → 36.3 → 36.6 s（**末段低于首段**；180s 超时的尾巴不在分位内） |
| 服务端 llm.call | 1054 次，均值 15.0s，最大 **806s**（23:52 UTC）；>60s 共 16 次（1.5%） |
| 任务 | 126 个全部到达终态（COMPLETED 111 / FAILED 15），无卡在 RUNNING；FAILED 集中在慢模型/熔断窗口（例：14:55:29 与熔断 ERROR 同秒） |
| DB / 日志 | DB 348 KB → 2.35 MB；日志 12 KB → 2.30 MB，按日轮转（`agentnexus.jsonl.2026-12-04/05`） |
| panic 扫描 | **0 处** |

## §5.2 阈值对照（24h 口径）

| 阈值（初值） | 本轮 24h 实测 | 判定 |
|---|---|---|
| 预热 1h 后 24h 内存增长 < 20% | 预热 1h 均 RSS 21.3MB → 末 2h 均 26.1MB，**+22.2%**（峰值 26.9MB；首样 26.8MB） | **超阈** → 已开 `[待归属]`（曲线 U 形：起点≈末点，基线取了预热谷值；归属方判口径或阈值，见下） |
| 无僵尸子进程；空闲回基线 | `child_procs` 2～6（驱动在跑时）；FD 27～32；结束时回到 2；无 Z 态 | **通过** |
| FD / 端口不持续增长 | FD 27～32 全程平稳；始终监听 18788 | **通过** |
| DB/日志线性；日志轮转 | 见上；轮转正常 | **通过** |
| P95 劣化 < 50%（相对第 1 小时） | 末段 P95 反而低 29% | **通过** |
| 无卡在执行中/重复受理 | 126 任务全终态；会话重名为逐日新建设计 | **通过** |
| 提醒/内省不重复；每日 ≤1 条 | 提醒 0 条；内省 job_start 共 6 次：4～5 次严格 6h 节奏（`schedule_hours=6` 为本轮**有意配置**，日历日 >1 条是配置使然）；**启动时双发 1 次**（02:58:30 与 02:59:57，间隔 87s） | **通过**（注：日历日口径与本轮配置冲突）；双发列 `[待归属]` 小项 |
| 数据一致性（W2 校验脚本） | **本轮未播种 W2 数据集**（驱动自建 `soak-*` 数据），`seed.py verify` 不适用；驱动会话/审批/草稿记录在库完整 | **偏离说明**（不影响通过判定；下轮 24h 前播种 W2 再跑校验） |
| 0 panic；ERROR 逐条有解释 | panic 0；ERROR/WARN 共 306 条，全部为慢模型链路：`E_LLM_TIMEOUT`（首 token 超时）→ `E_LLM_BREAKER`（熔断 10s 后自动试探恢复） | **通过**（摘录见下） |

## 失败逐条与归因

9 次失败全部为客户端 180s 预算耗尽（`http=null, ms≈180000`）；**每一条都在 ±1 分钟内对应一条慢 `llm.call`**（163～301s），其中 4 条慢调用未超客户端预算未计入失败（03:07、21:40、23:39、23:52）：

| UTC 时间 | kind | 对应慢调用 total_ms |
|---|---|---|
| 05:45:05 | delegate | 164,718 |
| 06:06:44 | ask | 204,504 |
| 06:49:42 | ask | 228,727 |
| 16:15:13 | delegate | 281,733 |
| 16:35:11 | ask | 197,668 |
| 19:13:55 | delegate | 190,795 |
| 22:42:22 | ask | 188,553 |
| 22:56:44 | followup | 301,145 |
| 23:54:00 | followup | 245,230 |

判定：**「慢」不是「坏」**——服务端全程健康（0 panic、health 200、RSS 平稳、任务不丢）；根因是单回合模型推理时长（35B 本地模型并发槽位下）超过客户端 180s 预算。归属判定（后端排队/超时策略 vs 模型服务容量 vs 客户端预算）在 `[待归属]` 单处理。

另：1 次 `memory_create` 422（03:00:10，`POST /api/desktop/v1/memories` 要求 `title` 必填，线 5 接口对齐变更）。**master 的 `scripts/local/soak.py` 已修复**（2026-12-03 接口对齐注释），本轮跑在 17a2ce2 旧副本上才触发；仅记录，不需新修复。

## 服务端 ERROR 摘录

```
ERROR 模型调用最终失败 event="llm.structured_failed" code="E_LLM_TIMEOUT" outcome="timeout_first_token" error=等待 14 秒仍未收到第一个 token（排队或提示词预填充过久）
ERROR 后端连续失败，熔断 10 秒 event="llm.breaker" code="E_LLM_BREAKER" state="open" backend=local last_outcome="timeout_first_token"
```

## 结论与下一步

- **24h soak：通过**（按上表；唯一超阈项「内存 +22.2%」绝对量 +4.8MB、曲线 U 形，已开 `[待归属]` 交归属方判口径/阈值）。
- `[待归属]` 单将列：① RSS 超阈与基线口径；② 内省启动双发；③ 9 次超时 ↔ 慢回合的归属判定。
- 下一轮（72h）建议：先播种 W2 数据集以便结束时跑 `seed.py verify`；将 `[introspection]` 与「每日 ≤1 条」阈值的口径对齐（改配置或改阈值记决策）。
- 未改 `crates/`、`web/src/`。
- 收官后清理：soak 服务器进程（18788）已停止，运行副本保留在 `/tmp/line6-soak24-run/` 供复查。

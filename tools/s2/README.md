# S2 轨迹对比工具（#685）

本仓 `crates/des`（an-des）与 MOM-MCP `mom-des` 的 M2 场景轨迹对比工具。对比协议见
[#685 留言](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/685)（归一化口径：
事件顺序三元组 / 工单状态转移 / 干预三断言——前缀不变、未来改变、同输入重放一致；
跨内核按业务语义级对比，不做逐事件对齐）。

## 归一化导出 schema（两边一致）

```json
{
  "engine": "an-des | mom-des",
  "crate_version": "…",
  "seed": 1, "start_minute": 497, "horizon_minutes": 240,
  "event_count": 12,
  "events": [{"minute": 0, "kind": "…", "source": "…", "asset": "…",
               "batch": "…", "customer": "…", "payload": {…}}],
  "truth_alarms": [{"kind": "…", "asset": "…", "root_causes": […]}]
}
```

## 产出方式

| 半边 | 命令 | 状态 |
|---|---|---|
| an-des | `S2_DUMP=1 CARGO_TARGET_DIR=target cargo test -p an-des --test s2_dump`（写 `docs/testing/evidence/s2-an-des-*.json`） | 夹具在 `crates/des/tests/s2_dump.rs`（本分支；**本 tick 无人值守无 cargo，未实跑——push 前必须补跑**） |
| mom-des | `tools/s2/run_mom_des.py`（stdio 驱动 mom-mcp 受信端：open_scenario → advance_to → 事件导出） | **未写**：需按 MOM-MCP 受信端真实工具名盘点后编写（本 tick 工作目录限制读不了 MOM-MCP clone） |
| 对比 | `tools/s2/compare_trajectories.py replay|cross|intervention …` | 已写；**未实跑（无 python 执行面）**——首次使用前先 `python3 -m py_compile` 语法检查 + 用样例自测 |

## 对比子命令

- `replay A B`：断言 ③（同引擎同输入重放一致）。
- `intervention base interp --until M`：断言 ①②（干预点前前缀逐事件不变；之后必须改变）。
- `cross A B --map map.yaml`：跨内核语义对比（事件类映射到统一业务词表后比对相对顺序）。
  事件类映射表待两边词表盘点后固化（`unmapped` 会让 cross 失败——设计如此，防止静默漏比）。

## 报告

两边都出导出后：跑三类断言 → 差异逐条归因 → `docs/testing/evidence/s2-*.md` 报告写明
两边 SHA 与命令。验收 2：无法归因的差异开单给第 7 线。

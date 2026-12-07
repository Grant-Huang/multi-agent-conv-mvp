# S2 DES 轨迹对比报告（#685，协议见该单 2026-12-05 草案留言）

状态：**进行中**——本仓侧协议断言 ①②③ 已实测成立；mom-des 侧开环轨迹、指纹与重放一致性已核；mom-des 干预差分半边待补（2026-12-05 夜间 tick 权限面收窄，外部二进制不可达，复现命令已给出）。

## 版本锚点

| 仓库 | 锚点 |
|---|---|
| 本仓（an-des 基线） | 分支 `line3/685-des-trajectory`，提交 `b7c719b2`（基于 master `b3b6f482` 一线） |
| MOM-MCP（mom-des） | master `5845fff348ba942897253db93433008fb14eb938`（PR #231 合并后） |

## 方法（三断言）

- ① **前缀不变**：干预点前已发生事件逐事件一致。
- ② **未来随干预改变**：干预后未来事件集合与非干预参照不同，且差异可归因。
- ③ **同输入重放一致**：同场景同种子同干预集重跑，轨迹逐事件一致。

归一化形状：`(minute, kind, asset, payload)` 序列；an-des 侧由 `crates/des/examples/dump_trajectory.rs` 与 `scripts/s2/andes_intervention.py` 导出，mom-des 侧由 `scripts/s2/momdes_trajectory.py` 导出（同一形状）。

## 本仓侧实测（an-des，decoy seed 5，start 497 horizon 240，干预点 514）

命令：

```bash
cargo run -p an-des --example dump_trajectory -- 5 decoy 497 240          # 非干预参照
python3 scripts/s2/andes_intervention.py target/debug/an-des-mcp 514 5 decoy 240   # 干预运行
python3 scripts/s2/andes_intervention.py target/debug/an-des-mcp 514 5 decoy 240   # 重放
```

实跑结果（2026-12-05，本会话记录的原始输出）：

- 非干预参照事件：`(513 vibration CNC-XX) (531 quality CNC-XX) (531 quality CNC-XY) (531 quality CNC-XZ) (568 order CNC-XX) (605 order CNC-XX)`
- 干预运行前缀：`(513 vibration CNC-XX)` → **① 成立**
- 干预运行全轨迹：`(513 vibration CNC-XX) (531 quality CNC-XY) (531 quality CNC-XZ) (568 order CNC-XX) (605 order CNC-XX)` → **② 成立**：531 的 **CNC-XX 质量报警消失**（维修消除该设备未来质量事件），XY/XZ 与订单事件不受影响——差异可归因于维修语义
- 干预回执：`{accepted_at: 514, complete_minute: 754, kind: maintenance, idempotency_key: s2-harness-maint-1, approval_ref: s2-harness-approval-1}`
- 重放运行与干预运行逐字节一致（除 receipt 中无随机成分）→ **③ 成立**
- P0 Script seed 1 附加核：确定性夹具 `crates/des/tests/s2_dump.rs` 同输入逐字节一致（2 passed）；干预点 512 时前缀 `(497 order)(503 vibration)(511 quality)` 与参照一致

## mom-des 侧已核（开环）

命令：

```bash
python3 scripts/s2/momdes_trajectory.py <mom-mcp>/target/release/mom-mcp 1 240
python3 scripts/s2/momdes_trajectory.py <mom-mcp>/target/release/mom-mcp 1 240 5 WO-1 "决策说明"   # 干预差分（待补 readiness 链）
```

实跑结果（2026-12-05，同会话）：

- `cnc` v2 + `cnc_wear` 模型包，seed 1：事件 `(3 cnc_vibration {asset: CNC-1, severity: warning, vibration_mm_s: 1.98}) (3 cnc_quality_check {asset: CNC-1, cpk: 2.778})`
- 工厂指纹：`factory-v1:sha256:883dc857…`（受信端返回；两次运行指纹一致）
- **③ 成立**：同输入重放两次，除 `run_id` 外逐字节一致
- 受信端 `open_scenario` schema 不收 `seed`（默认 1；种子归受信控制面）——与 P0 seed 1 口径恰好对齐

## 差异逐条归因（验收 2）

| # | 差异 | 归因 | 状态 |
|---|---|---|---|
| 1 | mom-des 无插单类订单事件 | 结构性：订单在 MOM-MCP 属业务投影（`work_orders` 预置、经执行工具驱动），非 DES 抽样事件；an-des 的 order 是场景事件。语义等价：两侧都有"订单→扰动→质量"叙事，载体不同 | 已归因 |
| 2 | 分钟轴不同（an-des 自 start_minute 497 起、mom-des 自 0 起） | 内核约定不同；协议已定为语义级对比，相对顺序一致即可 | 已归因 |
| 3 | 资产命名（CNC-XX vs CNC-1） | 场景定义不同；归一化按 asset 字段携带，不要求同名 | 已归因 |
| 4 | mom-des 干预语义走业务决策写入（暂停/维修/恢复经执行工具，MOM-MCP P25-07 已验收决策重跑一致），an-des 走 `Sim::intervene` 机制级冻结 | 机制层不同源；对比需补 mom-des 干预差分半边 | **待补** |

## 待补项与复现

1. **mom-des 干预差分**（差异 #4 的半边）：经受信执行端做业务决策后对比"业务结果"维度（工单状态转移，get_work_order 终态）。**已定位接口链路**：cnc v2 已冻结 `hold_work_order`（TOOL_UNAVAILABLE 实测）；`release_order` 需要 `get_release_readiness` 返回的 `definition_selection` + `snapshot_fingerprint`（64 位十六进制）——多步链路：readiness → release → get_work_order 终态对比。驱动已扩展决策注入与终态捕获（`scripts/s2/momdes_trajectory.py` 可选参数），命令模板：
   ```bash
   python3 scripts/s2/momdes_trajectory.py <mom-mcp> 1 240   # 现有开环基线
   # 干预变体：待补一个小节脚本（hold_work_order + resume + read_events 差分）
   ```
   2026-12-05 夜间 tick 权限面收窄（仅仓内可执行），待完整权限面恢复后补跑并把 JSON 落入本目录。
2. 结论回帖 #677 在本报告随 PR 合并后发出；退役评审由宪章与设计线发起（本单不做）。

## 判定

- 协议三断言在本仓侧全部成立；mom-des 侧重放一致性与开环轨迹已核。
- 差异均有归因（3 条结构性已解释、1 条待补半边后闭环）；**没有无法解释的差异需要开单给第 7 线**（如补跑中发现，按验收 2 开单）。

# 实验运行的趋势数据字段冻结：trend.series[] = { key, label, unit, points }

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-07 |
| 来源 | 助手建议（第 0 线 2026-12-06 在 #749 答复 A4 时提出，基于第 1 线的暂定形状；第 3 线 24 小时异议期内未提异议）。用户未单独表态 |
| 状态 | 有效 |
| 影响范围 | [WORLD_ADAPTER](../mom/WORLD_ADAPTER.md) 第 4.6.6 节（`timeline` 响应的趋势字段，公开 HTTP 接口）；第 3 线 #749 P3（timeline）实现；第 1 线 `web/src/desktop/experimentRun.ts` 的 `normalizeTrend`；[MOM_DESK](../mom/MOM_DESK.md) 第 6.1 节 |
| 相关设计 | [SIM_SCENARIOS](../mom/SIM_SCENARIOS.md) 第 7 节（趋势口径）；[决定 2026-12-05-exp-run-view-trend-shape](2026-12-05-exp-run-view-trend-shape.md)（第 1 线暂定形状） |

**一句话结论**：时间线响应用 `trend.series[]` 给趋势，每项 `{ key, label, unit, points: [[绝对虚拟分钟, 数值], …] }`，首批四个 `key` 对应 SIM_SCENARIOS 第 7 节的四项公共口径，设备状态的状态码表放在 `trend.state_codes`；新指标只追加 `key`，不改已有含义。

## 背景

- SIM_SCENARIOS 第 7 节定了趋势的口径（设备状态、在制、累计合格产出、超期未完工单），并写“公开字段名在 WORLD_ADAPTER 第 4.6.6 节冻结”；但 4.6.6 节只有一句“时间线同时提供趋势数据”，没有字段（审查 V-11）。
- 第 1 线实现实验运行视图（#755，PR #819 已合并）时先按自己暂定的形状读取，并记了决定 2026-12-05-exp-run-view-trend-shape；2026-12-06 在 #749 请第 3 线确认。
- 公开 HTTP 接口的字段属第 0 线设计（AGENTS.md「跨线分工」①）。

## 问题

前后端各按各的理解实现，趋势图会对不上；第 3 线做 #749 P3（timeline）前需要一份冻结的字段。

## 决策依据

1. 第 1 线暂定形状（`trend.series[] = { key, label, points }`）已在 master 上实现并有单元测试（决定 2026-12-05-exp-run-view-trend-shape，`web/src/desktop/experimentRun.ts`）；沿用它前端改动最小。
2. SIM_SCENARIOS 第 7 节：统计粒度是“每个已提交的虚拟分钟一行，与快照水位使用同一分钟边界”；设备状态是“按设备”。所以设备状态拆成每台设备一个 `key`，点的时间用绝对虚拟分钟。
3. 设备状态是类别值，画图需要状态码到名称的对照，所以加 `trend.state_codes`；数值序列需要单位，所以加 `unit`。
4. 第 0 线 2026-12-06 04:18Z 在 #749 发出 A4 答复并给 24 小时异议期；至 2026-12-07 04:18Z，第 3 线已在 #749 开工 P1（09:12Z 留言“A1～A5 答复已读”），未对 A4 提异议。

## 定了什么

| 编号 | 内容 |
|---|---|
| TF-01 | `GET /api/world/{backend}/runs/{run_id}/timeline` 的响应带 `trend.series[]`，每项 `{ key, label, unit, points }`，`points` 为 `[[绝对虚拟分钟, 数值], …]`，每个已提交分钟一个点 |
| TF-02 | 首批 `key`：`equipment_state:<设备 id>`、`wip`、`good_output_cum`、`overdue_orders`；`label` 为中文名；`unit` 为单位文字，状态码序列为空字符串 |
| TF-03 | 设备状态码表放在 `trend.state_codes`（状态码 → 中文名） |
| TF-04 | 新指标（设备健康、各车间特有指标）只追加新 `key`，不改已有 `key` 的含义；追加时第 3 线开会签小单给第 0 线 |
| TF-05 | 读不到或形状不符时前端不画图、不报错（沿用第 1 线决定） |

## 简单设计

见 [WORLD_ADAPTER](../mom/WORLD_ADAPTER.md) 第 4.6.6 节“重看”一条下的字段说明：趋势随 timeline 一起返回，按分钟对齐快照水位，回放和实验入口用同一份数据。

## 没选什么

| 做法 | 为什么没选 |
|---|---|
| 另开一个 `/trend` 接口 | 趋势与时间线同一分钟边界、同一运行，分开会出现两次读取不一致；4.6.6 节原文也是“时间线同时提供” |
| 设备状态用一个序列、值为对象 | 前端已按“一个 key 一条数值序列”实现，对象值要改前端绘图且不便追加 |
| 不给单位 | 不同车间指标单位不同（件、单、分钟），前端无法正确标轴 |

## 影响与后续

- 第 3 线：#749 P3（timeline）按本决定实现，并登记用例。
- 第 1 线：核对 `normalizeTrend` 是否接受 `unit` 与 `trend.state_codes`（多余字段应忽略，不报错），按 TF-02 的 `key` 显示中文名。
- 第 7 线：来源侧趋势序列（#759）的字段由第 3 线映射到本形状，来源字段名不受本决定约束。

## 出问题先看

- 趋势图不出现：对照 TF-01 检查 timeline 响应里 `trend.series` 的形状；再看前端 `normalizeTrend`。
- 某台设备状态显示成数字：查响应里有没有 `trend.state_codes`。

## 变更记录

| 日期 | 变化 | 关联 |
|---|---|---|
| 2026-12-07 | 新建 | #749 A4；审查 V-11 |

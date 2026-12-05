# 视图描述契约 ViewSpec（草案）

| 项目 | 内容 |
|---|---|
| 层级 | D1（见 [DEV_STANDARD.md](../../DEV_STANDARD.md) 第 2、3 节） |
| 状态 | **用户已按推荐批准（2026-12-04，见[决定 2026-12-04-generative-ui-g0-choices](../decisions/2026-12-04-generative-ui-g0-choices.md)），第 4 线已于 2026-12-04 会签通过（[#604](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/604)：结构化输出可行、字段够用；V10 与 RelOS 的叫法对应待第 5 线会签后钉死）**；`ChatCard::View` 类型随 G1 PR ① 入库。本文件是 [#603](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/603) G0 的交付物之一 |
| 服务宪章 | CH-U6（AI 决定展示什么，固定组件决定怎么展示）、CH-P8（真实/仿真/模拟可辨）、CH-G3（选择可复盘） |
| 负责线 | 第 1 线（契约与前端渲染）；展示决策与结构化输出由第 4 线配合（[#604](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/604)） |
| 来源 | [特性设计 generative-ui](../features/generative-ui/README.md)；[决定 2026-12-04-generative-ui](../decisions/2026-12-04-generative-ui.md)（D-17～D-24，用户 2026-12-04 回复“全部按建议”） |

## 1. 范围

对话里“图表卡”的数据描述：模型（或规则）只输出这份描述，前端用唯一的图表引擎渲染。**不适用于**桌面栏目布局（见 [layout-spec.md](layout-spec.md)）、也不是外部 agent 的界面协议。

### 1.1 渲染层：编译到 A2UI（D-45，只读）

[决定 2026-12-04-a2ui-render-layer](../decisions/2026-12-04-a2ui-render-layer.md)（部分取代 D-17）：

- 模型仍只输出本契约的 ViewSpec，**不直接输出 A2UI**；
- 服务端校验 ViewSpec、附上数据快照（V11），再编译成 A2UI 消息；前端用 `@a2ui/react` 渲染；
- 图表是注册的自定义组件，内部用 Vega-Lite；
- 本期只读：不做表单、输入框、按钮和动作回传；
- 版本锁精确版本；不认识的组件或更高协议版本，降级为“表格 + 提示”（D-45·4）；
- 编译发生在服务端哪一层、快照如何进入 A2UI 数据模型，随 `ChatCard::View` 的方案写清（D-44·5）。

## 2. 现状

| 位置 | 现状 |
|---|---|
| `crates/core/src/lib.rs`（`ChatCard`，约 482 行） | 结构化卡片枚举，没有 `view` 类型 |
| `web/src/components/ChatCards.tsx` | 按卡片类型渲染，不渲染模型生成的 HTML |
| 分析结果 | 只用文字和 markdown 表格呈现 |

## 3. 已确认的不变量

编号 V 系列。来源是特性设计里用户已确认的需求（REQ-generative-ui-xx，状态“已确认”）和决定 D-17～D-24。

| 编号 | 不变量 | 来源 |
|---|---|---|
| V1 | 组件只能是白名单：指标卡、柱/条、折线、表格、文字。模型不得输出 HTML、脚本、表达式、SQL 或图表引擎配置 | D-17；设计第 1 节“不做什么” |
| V2 | 描述里的数字只来自工具或查询结果（数据引用），**不得**是模型复述的数字。没有数据来源就不生成 view，文字回答注明“尚无系统数据核验” | D-19；REQ-02 |
| V3 | 数据点少于 3 个，或文字说得清时，不画图 | REQ-01 |
| V4 | 每张图表卡必须带：截至时间、口径与单位、来源强弱、真实/仿真/模拟标记 | REQ-03；D-11；CH-P8 |
| V5 | 切换指标、切换图形类型、“切换为表格”只在前端本地完成，**不调用模型** | REQ-04 |
| V6 | 对话修改（“改成横向”“加目标线”）产生**同一卡片的新版本**，可撤销；目标值须来自配置或用户明确输入，并标来源 | REQ-05 |
| V7 | 渲染只在本机：断网可渲染，运行时无对外请求 | REQ-06；D-18 |
| V8 | 每次图表选择（含规则判定、候选、结果）留记录：依据、候选、结果 | REQ-13；CH-G3 |
| V9 | 固定到桌面的图表首期是**快照**：数据不变，标明截至时间 | REQ-12；D-22 |

## 4. 建议补充的不变量与字段约定（助手建议，用户批准后移入第 3 节）

字段名、结构是助手建议，G0 起草用，未经用户确认。

```jsonc
{
  "schema_version": "1",
  "view_id": "view-…",             // 同一卡片的所有版本共用
  "revision": 1,                    // 每次对话修改 +1；撤销=回到旧 revision，不删历史
  "kind": "bar",                    // metric | bar | line | table | text（V1 白名单）
  "title": "各产线 OEE",
  "data_ref": { "source_id": "mom.line.metrics@1", "query_id": "q-…" },  // V2：数据来自哪次查询
  "fields": { "category": "line", "values": ["oee", "output", "fpy"] },   // 本地可切换的指标
  "unit": { "oee": "percent", "output": "count", "fpy": "percent" },
  "as_of": "2026-12-03T00:00:00-08:00",            // V4 截至时间
  "caliber": "近 7 天加权平均",                    // V4 口径（白话）
  "source_strength": "system_exact",               // V4：见下表
  "data_mode": "simulated",                         // V4：real | simulated | mock（CH-P8）
  "axis": { "min": 0, "max": 100 },                 // 可选；V6 的“目标线”放这里并标来源
  "targets": [ { "value": 85, "source": "config:oee_target" } ],
  "decision": { "rule": "categorical-x-one-value", "candidates": ["bar", "table"], "chosen": "bar" }  // V8
}
```

| 建议 | 内容 | 理由 |
|---|---|---|
| V10 | `source_strength` 取四档：`system_exact`（系统记录且精确关联）、`system_window`（系统记录但只到批次或时间窗）、`document`（文档）、`statement`（陈述或推断）；界面用白话，不显示字母或英文值 | D-11 的四档；叫法与 RelOS“业务事实、推断、系统观测、报告”对齐，**不出两套叫法**（D-11 要求），具体对应由第 4 线 / RelOS 会签 |
| V11 | 卡片存**数据快照**：服务端在生成卡片时把查询结果行拷进卡片（来自工具结果，不经过模型），前端据此渲染；`data_ref` 只作溯源；快照最多 200 行、单卡 JSON 不超过 64 KB，超出降级为“表格 + 提示”（[决定 2026-12-04-view-card-g1-design](../decisions/2026-12-04-view-card-g1-design.md)） | 使卡片断网可渲染（V7）、历史稳定、V9 的“固定后数据不变”无需再查；与 V2 不冲突（数字来自工具结果而非模型复述） |
| V12 | `source_strength` 为 `document` 或 `statement` 时，卡片上必须显示“尚无系统数据核验” | D-11 第 4 点 |
| V13 | 描述里的字段名只能引用 `data_ref` 返回的列；引用不存在的列时拒绝生成并降级为文字 | 防止模型编造列；与 V2 配套 |
| V14 | 前端对不认识的 `kind` 或更高 `schema_version` 降级为“表格 + 提示”，不白屏 | 版本演进安全 |

## 5. 已定与待办（用户 2026-12-04 按推荐定，见上方决定）

1. **图表引擎（已定）**：Vega-Lite，依据见 [G0 POC 结果](../features/generative-ui/G0-engine-poc.md)。契约本身与引擎无关（引擎配置由我们的代码从 ViewSpec 映射，不由模型输出）。
2. **V11（已定：采纳）**：卡片存数据快照。
3. **V10 的四档与 RelOS 现有叫法的对应（待办）**：需要第 4 线和 RelOS 设计会签。
4. **`ChatCard` 新增 `view` 类型（待办）**：枚举与 TypeScript 绑定改动（`crates/core`，会重新生成 `web/src/bindings/`），G1 开工前另出方案。

## 6. 验收

对应特性设计的 REQ-generative-ui-01～06、13；用例已登记在 `docs/testing/features/generative-ui.yaml`（2026-12-05 起写实际用例编号，仍待建的明确标出）。

| 不变量 | 用例（2026-12-05 状态） |
|---|---|
| V1、V13、V14 | `UT-VIEW-PRECHECK`（渲染前预检）；`E2E-VIEW-FALLBACK`、`E2E-VIEW-FALLBACK-NOA2UI`、`E2E-VIEW-FALLBACK-PROTO`、`E2E-VIEW-FALLBACK-SCHEMA`（目录外组件、缺编译消息、协议和契约版本更高，都降级为表格 + 提示） |
| V2、V3、V12 | `RT-VIEWDEC-02`、`RT-VIEWDEC-04`（无来源不出图、点数少只出文字）；`E2E-VIEW-RENDER-DOC`（文档来源显示“尚无系统数据核验”） |
| V4 | `E2E-VIEW-RENDER` |
| V5 | `E2E-VIEW-LOCAL`（过程中没有任何 `/api` 请求） |
| V6 | 待建（对话改图，REQ-05 未做） |
| V7 | `E2E-VIEW-OFFLINE` |
| V8、V9 | V8：`RT-VIEWDEC-03`；V9（固定后数据不变）待建 |

# 展示决策 G1 设计：规则先判给候选，模型只在候选内选，数字只从快照来

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-04 |
| 来源 | 助手建议（第 4 线在 [#604](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/604) 07:29 预备意见 + 23:12 会签 + 本记录；设计边界来自已确认的 [generative-ui 设计 §3.2](../features/generative-ui/README.md) 与 [决定 2026-12-04-generative-ui](2026-12-04-generative-ui.md) D-17～D-24、[决定 2026-12-04-a2ui-render-layer](2026-12-04-a2ui-render-layer.md) D-45，未经用户逐条再确认） |
| 状态 | 生效（2026-12-04 起；RT-VIEWDEC-01～05 已 Green，实现见 `crates/runtime/src/view_decision.rs`） |
| 影响范围 | 对话前台展示决策（#604，第 4 线）；`crates/runtime/src/view_decision.rs`（新）、`conversation.rs`（Respond 路径挂展示决策）、`prompts.rs`（选择提示词）、`docs/DESIGN.md` 10.3（事件 `conversation.view_decision`） |
| 相关设计 | [view-spec](../contracts/view-spec.md)（V1～V14）；[features/generative-ui](../features/generative-ui/README.md) §3.2；[决定 2026-12-04-view-card-g1-design](2026-12-04-view-card-g1-design.md)（第 1 线的编译与上限） |

**一句话结论**：对话前台决定「文字还是图表」时，规则层（程序）按数据形状产出候选——无来源只给 text（V2/D-19）、少于 3 个数只给 text（V3）；模型用 json_schema 结构化输出在候选内选类型与列引用，**选择 schema 没有数值字段**，模型复述的数字无处可放；解析后再比对快照列集（V13），构建走 `build_view_card`，任何拒绝都降级为文字；每次决策发事件 `conversation.view_decision` 留痕（V8/CH-G3）。

## 背景

- #604 G0 会签通过后，G1 展示决策是第 4 线剩余工作；第 1 线的 `build_view_card`（#708）已提供唯一生成入口，展示决策代码把「选好的类型 + 工具结果快照」交进去。
- 会话前台现状：直接回答（respond）路径前台模型不跑工具；委派任务的结果经编排层交付（`orchestrator.rs` 是高风险文件）。目前运行时还没有“工具/连接器结果 → 结构化快照”的通路。

## 问题

1. 「文字还是图表」的判定权怎么分：规则判什么、模型判什么；
2. D-19（模型复述的数字不能进 ViewSpec）在结构化输出侧怎么保证；
3. 展示决策挂在哪、材料从哪来（不改高风险文件、不改 HTTP API 与 `AgentAdapter`）。

## 决策依据

1. 设计 §3.2 已确认的形状表（单值→指标卡、分类→柱图、时间序列→折线、多维→表格、少于 3 个数或文字说得清→只用文字）与「规则先判；模型只在规则给出的候选里选」。
2. 本线 #604 07:29 预备意见与 23:12 会签：判定权在程序（V3 规则层在候选生成阶段直接只给 text）；`build_view_card` 已把数字唯一来源锁在 `rows` 快照（RT-VIEW-01～07 证据）。
3. 现有一回合两步结构化输出（turn_decision / route_decision）稳定运行，`LlmClient::chat_json` 支持 json_schema 硬约束（路由评测样本见 #648）。

## 定了什么

1. **判定权分层**：规则层 `rule_candidates` 按形状表产出候选（无来源 `no_source`→只 text；无行→只 text；全文字列→3 行以上 text+table，以下只 text；单值→text+metric；两行 `few_points`→只 text；时间序列→text+line+table；分类→text+bar（列≥3 时加 table）；其余→text+table）。`text` 恒在候选里，模型可以选「不画图」；候选只剩 text 时**不调用模型**。
2. **模型输出面**：`view_choice` schema 的 `kind` 枚举=候选、`category`/`values` 枚举=快照列 key，只有字符串与列引用，**没有数值字段**（D-19 不是禁令，是「无处可放」）。
3. **三道校验**：schema 枚举（语法）→ 解析后校验（类型在候选内、列引用在快照列集内，V13 的前台执行位，**不重试、直接拒绝**）→ `build_view_card`（V1/V2/V3/V13/V8 一致性 + 上限）。任何一道不过都降级文字，结局记 `Rejected` 原因。
4. **挂接点**：`conversation.rs` Respond 路径，材料经注入式 `ViewSource` 接口提供（同 `set_material_source` 先例）；不注入时行为与以前完全一致。卡片在消息落库后用已有的 `update_message_card` 补写（保住流式 `reply_id`），`store.rs`/`orchestrator.rs`/`registry.rs`、HTTP API、`AgentAdapter` 都不改。
5. **无来源注明**：材料带数字但无 `data_ref` 时，回答追加 `view_card::UNVERIFIED_NOTICE`（「尚无系统数据核验」，V2）。
6. **留痕**：事件 `conversation.view_decision`（DESIGN.md 10.3 已登记）记 `rule`/`candidates`/`chosen`/`outcome`（`card`/`text`/`rejected`/`model_failed`/`source_error`），关联 `conv_id`（无任务，`task_id` 可空）；卡片 `decision` 字段随卡落库。**事件不带编译后的组件摘要**：留痕链路是 事件→view_id→卡片本体，摘要属重复数据。
7. **V10 ↔ RelOS 对应**：`SourceStrength` 四档在证据侧与证据 ACL 的来源强弱标记一致；RelOS（第 5 线）侧会签后钉死，对应表入契约。

## 没选什么

| 做法 | 为什么没选 |
|---|---|
| 模型自由选类型，规则只做事后否决 | 设计 §3.2 明确「规则先判」；候选内枚举让「只能在候选里选」成为语法约束而不靠提示词 |
| schema 里给 `rows`/数值字段让模型填 | D-19 直接违反；快照必须服务端拷贝（V11，RT-VIEW-02 已锁） |
| 校验不过就让模型重试 | 未知列 / 越候选是结构性越权，重试给模型「再猜一次」的空间；直接降级文字更稳 |
| 卡片随消息一次写入（新增 `add_message_with_card` 带 id 变体） | 要改 `store.rs`（高风险文件）；`update_message_card` 已存在，补写即可保住流式消息 id |
| 展示决策挂 orchestrator 交付路径 | `orchestrator.rs` 是高风险文件；#604 把本线范围定为对话前台（conversation.rs/prompts.rs）；委派结果的图表化等“工具结果→快照”通路落地后另出方案 |

## 影响与后续

- 展示决策已可用，但**真实数据通路未接**：`ViewSource` 目前只有测试实现；连接器查询 / MOM 指标接入时由持有方实现该接口（届时材料带 `data_ref` 才会有卡）。
- 第 1 线 PR ③（前端渲染）消费 `ChatCard::View`；本线不改前端。
- G2（定制桌面 LayoutSpec）另开派工单，见 #604 预告。

## 出问题先看

- 该出卡没出卡：查 `conversation.view_decision` 事件的 `outcome`（`source_error`＝材料源读取失败；`rejected`＝校验/构建拒绝，`reason` 有白话原因；`model_failed`＝模型调用失败）。
- 卡上数字可疑：比对卡 `rows` 与 `data_ref` 指向的工具结果——两者必须逐字一致（V11）；不一致是缺陷，不是模型问题。

## 变更记录

- 2026-12-04：首版（RT-VIEWDEC-01～05 Green，#604 G1 第 4 线部分）。

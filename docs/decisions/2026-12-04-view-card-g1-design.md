# 会话图表卡 G1 设计：`ChatCard::View` 存快照与编译好的 A2UI，行数上限 200、单卡 64 KB

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-04 |
| 来源 | 用户确认（2026-12-04 在 #603 回复“603：按推荐，依赖同意”，所指为第 1 线 `ChatCard::View` 方案“需要你决定”的三项，方案见 [#603 留言](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/603#issuecomment-7425265422)） |
| 状态 | 部分生效：三项选择即日有效；`an-core` 类型与绑定的改动要等第 4 线在 #604 会签 view-spec 后才开始 |
| 影响范围 | 会话图表（#603，第 1 线）；对话前台展示决策（#604，第 4 线）；共享契约 `docs/contracts/view-spec.md` V11；`crates/core`（`ChatCard`）、`crates/runtime/src/view_card.rs`（新）、`web/` |
| 相关设计 | [features/generative-ui](../features/generative-ui/README.md)；[view-spec](../contracts/view-spec.md) V11；[G0-engine-poc](../features/generative-ui/G0-engine-poc.md)（含 A2UI 实测）；[决定 2026-12-04-generative-ui-g0-choices](2026-12-04-generative-ui-g0-choices.md)（D-44·2、D-44·5）；[决定 2026-12-04-a2ui-render-layer](2026-12-04-a2ui-render-layer.md)（D-45） |

**一句话结论**：图表卡在 `card_json` 里同时存 `ViewCard`（含数据快照，事实来源）和写入时编译好的 A2UI v1.0 消息；快照最多 200 行、单卡 JSON 不超过 64 KB，超出降级为“表格 + 提示”；新增 `@a2ui/react`、`@a2ui/web_core`（精确锁 0.17.0）、`vega-lite`、`vega`、`zod` 五个 npm 依赖，全部按需加载。

## 背景

- D-44·5 要求 `ChatCard` 新增 `view` 类型时另出方案；D-45 把会话界面的渲染层定为 A2UI（只读），模型只输出 ViewSpec，服务端编译成 A2UI。
- 卡片已存在 `messages.card_json` 列（整段 JSON），新增枚举变体不需要改表（`crates/runtime/src/store.rs:968-975` 补列、`:1247` `add_message_with_card`）。
- 术语：**ViewSpec / ViewCard** 是本项目自有的图表描述；**A2UI** 是 Google 发起的开源 Agent 界面协议，客户端用本地组件目录渲染，不执行 agent 发来的代码。

## 问题

方案里有三处需要用户拍板：快照的上限没有数；卡片里存一份还是两份；新增依赖要同意。不定这三项，G1 的类型和用例写不下去。

## 决策依据

1. 用户 2026-12-04 回复“603：按推荐，依赖同意”：推荐项即方案“需要你决定”里标为推荐或建议的做法。
2. D-44·2 只写“设行数上限”，没有给数（[g0-choices](2026-12-04-generative-ui-g0-choices.md)）。200 行与 64 KB 是**助手建议值，没有压测依据**：G0 文档写常见规模是几十个点，留约 4 倍余量；两处各存一份行数据，64 KB 内可控。G1 压测后若不合适，改数字走本记录的变更记录。
3. A2UI 实测（[G0-engine-poc](../features/generative-ui/G0-engine-poc.md) “A2UI 实测”节）：协议版本为 1.0，渲染库 0.x 连续有 BREAKING CHANGE，所以存**协议层**的消息比存库内部结构稳；A2UI 自身约 +106 KB gzip、Vega-Lite 约 269 KB gzip，必须按需加载。
4. 只存 `ViewCard`、渲染时再编译，编译就要放前端（TS 再写一份校验和编译），或每次读取时在服务端编译，与 D-45“服务端校验并编译”更难对齐。
5. 许可证：实测时 `@a2ui/react` 为 Apache-2.0（`npm view @a2ui/react@0.17.0 license`）；其余包入库前核对。

## 定了什么

1. **存两份**：`ChatCard::View { view: ViewCard }`，`ViewCard` 含快照 `rows`、`columns`、`as_of`、`caliber`、`source_strength`、`data_mode`、`data_ref`、`decision` 等（字段以 view-spec 第 4 节为准），另带 `a2ui`（编译好的 A2UI v1.0 消息数组）。渲染用 `a2ui`；降级成表格用 `rows`；协议升级时从 `ViewCard` 重新编译。
2. **上限**：快照最多 **200 行**，单卡 JSON 不超过 **64 KB**。超出时 `build_view_card` 拒绝生成图表，调用方降级为“表格 + 提示”（D-44·2）。
3. **依赖**：`@a2ui/react` 0.17.0、`@a2ui/web_core` 0.17.0（精确版本，不用 `^`）、`vega-lite`、`vega`、`zod`；A2UI 渲染器与 Vega-Lite 都在出现图表卡时才 `import()`，不进首屏。
4. **编译与校验位置**：服务端新文件 `crates/runtime/src/view_card.rs` 一处完成 V1/V2/V3/V12/V13 校验、行数与大小上限、A2UI 编译；组件目录 `agentone/view/v1`（协议 1.0）只注册 Column、Text、Metric、Table、Chart，不注册可交互组件。
5. **不改高风险文件**：`store.rs`、`orchestrator.rs`、`registry.rs` 不动。
6. **分三个 PR，各自合 master，不堆叠**：① `an-core` 类型与绑定、用例登记与 Red（**等第 4 线会签后开**）；② `view_card.rs` 与 RT-VIEW 转 Green；③ 前端渲染、降级与 E2E 转 Green。

## 简单设计

方案全文见 [#603 留言](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/603#issuecomment-7425265422)。要点：快照经一条 `updateDataModel`（`path: "/"`）进入 A2UI 数据模型，组件用 `@path` 绑定，组件树里不出现数字字面量；未知组件、高协议版本、缺编译消息都在前端预检后降级为“表格 + 提示”；本地切换指标 / 类型 / 表格是 Chart 组件自己的状态，不走 A2UI 动作、不调模型。

## 没选什么

| 做法 | 为什么没选 |
|---|---|
| 只存 `ViewCard`，渲染时再编译 | 见依据 4：编译放前端要再写一套，放服务端读取时编译则每次读都算 |
| 只存编译后的 A2UI | 降级成表格和 V8 留痕缺少结构化来源；协议升级无法重编译 |
| 不设行数上限 | 大结果撑大会话存储和页面（g0-choices 已否决） |

## 影响与后续

- `docs/contracts/view-spec.md` V11 补一句指向本记录的上限数字（本 PR）。
- 第 4 线（#604）：会签 view-spec；会签后第 1 线开 PR ①。
- 第 1 线：PR ①②③；G1 压测后复核 200 行 / 64 KB。
- REQ-05（对话修改出新版本）和 REQ-13 的选择留痕事件名放 G1 末尾单独一个 PR，视 #604 进度。

## 出问题先看

- 图表没出来、显示成表格：看卡片 `a2ui` 是否缺失、行数是否超 200、JSON 是否超 64 KB、前端控制台的预检报错。
- 数字与系统不一致：先看 `data_ref` 对应的查询，再看快照是否被拒绝或降级。

## 变更记录

| 日期 | 变化 |
|---|---|
| 2026-12-04 | 新建 |

# 会话图表引擎选 Vega-Lite；ViewSpec 卡片存数据快照；两份契约按建议批准、待第 4 线会签

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-04 |
| 来源 | 用户采纳（2026-12-04 在 #603 回复“按推荐来”，所指为第 1 线 G0 结果里“需要用户决定”的三项及各契约第 5 节的建议）；契约会签待第 4 线（[#604](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/604)） |
| 状态 | **已取代**（被 [2026-12-04-generative-ui-g0-choices](2026-12-04-generative-ui-g0-choices.md) 取代：同一组选型，审查会话那份逐条编号为 D-44·1～D-44·10，内容更全；本文件只保留作为第 1 线当时的记录，不再更新） |
| 影响范围 | 会话图表卡（G1）、桌面布局（G2）；共享契约 [view-spec](../contracts/view-spec.md)、[layout-spec](../contracts/layout-spec.md) |
| 相关设计 | [features/generative-ui](../features/generative-ui/README.md)；[G0 引擎 POC 结果](../features/generative-ui/G0-engine-poc.md)；上游决定 [2026-12-04-generative-ui](2026-12-04-generative-ui.md)（D-18 要求只选一个引擎） |

**一句话结论**：图表引擎选 **Vega-Lite**（`vega-lite` 编译 + `vega` 视图，不带 `vega-embed`）；ViewSpec 采纳 V11（服务端把工具结果行拷进卡片）；两份契约的建议项按第 1 线建议定下，待第 4 线会签后生效，G1 才能开工。

## 背景

- D-18 规定图表只用一个引擎、由第 1 线 POC 选定，候选 GPT-Vis 与 Vega-Lite，硬门槛是断网可渲染、许可证可用、体积可接受（[上游决定](2026-12-04-generative-ui.md) 第 2 条）。
- G0（[#603](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/603)）已用同一份模拟 SMT 数据实测并起草两份契约，PR [#666](https://github.com/Grant-Huang/multi-agent-conv-mvp/pull/666) 已合并（合并只表示草案入库，不表示选型已批准）。

## 问题

不定下来，G1 无法动 `ChatCard` 和前端渲染；契约不批准，第 4 线的展示决策和结构化输出没有可对的约定。

## 决策依据

1. 用户 2026-12-04 在 #603 回复“按推荐来”。推荐内容见 #603 的 G0 结果评论（引擎选 Vega-Lite；V11 采纳；契约第 5 节各项按建议）。
2. 实测（容器 Chromium，模拟数据；数字与复现见 [G0-engine-poc.md](../features/generative-ui/G0-engine-poc.md)）：两个引擎断网渲染都通过（外部请求 0）；页面实际加载的 JS gzip，GPT-Vis 714 KB、Vega-Lite 269 KB；Vega-Lite 有公开的选中事件，GPT-Vis 1.4.1 没有（`onChartReady` 只在类型声明里，JS 里没有引用）；许可证闭包两者都无 GPL 类、无未知。
3. V11 的理由：卡片自带数据行，断网可渲染（REQ-06）、历史稳定、固定到桌面为快照（REQ-12）无需再查；数字来自工具结果而非模型复述，不违反 D-19。（推断：采纳后新增的存储量是每张图表卡一份结果行，量级随卡片数线性增长，未实测。）

## 定了什么

1. 图表引擎：Vega-Lite（`vega-lite` + `vega`），按需加载（出现图表卡时才 `import()`），不进首屏。不用 `vega-embed`；禁止使用远程渲染服务。
2. ViewSpec V11 采纳：服务端生成卡片时把查询结果行拷进卡片。
3. 契约第 5 节其余建议项按第 1 线建议：
   - ViewSpec：`ChatCard` 新增 `view` 类型的枚举与绑定改动在 G1 开工前另出方案；V10 四档与 RelOS 现有叫法的对应由第 4 线和 RelOS 设计会签。
   - LayoutSpec：L12 首批栏目清单按建议；L16 存储方式 G2 开工前再定，G0/G1 不动存储；浮动会话框预设位置为底部居中、右下、左下；窄屏按 `y` 再按 `x` 排序。
4. 生效条件：两份契约状态为“用户已批准，待第 4 线会签后生效”。会签前，G1 的**数据与决策接口**部分（V2、V8、V10 等）不动；第 1 线可先做不依赖第 4 线的部分（前端渲染、表格替代、本地切换），具体边界在 G1 方案里写。

## 没选什么

- **GPT-Vis**：体积约为 Vega-Lite 的 2.7 倍；无公开选中事件；渲染到 `<canvas>`，只能靠表格替代做无障碍。它的现成样式与 28 种分析标注本期用不上（D-17 模型只输出 ViewSpec、D-24 不做分析类组件）。
- **V11 的反面（渲染时按 `data_ref` 现查）**：要新增查询接口，且断网渲染要另行保证。

## 影响与后续

- 第 1 线：G1 开工前先建 `docs/testing/features/generative-ui.yaml` 与用例，并在 #603 贴 G1 方案（`ChatCard::View`、绑定重新生成）。
- 第 4 线：在 #604 会签两份契约；V10 与 RelOS 叫法对应；展示决策与结构化输出。
- 没测的风险（见 G0 文档）：严格 CSP 下 Vega 的表达式编译需 `vega-interpreter`；只测了 Chromium 与 3 个数据点。G1 实现时确认。

## 出问题先看

- 图表加载时有对外请求：查是否误引入 `vega-embed` 的“Open in Vega Editor”或远程 schema 拉取。
- 前端包体积突增：查是否把 Vega 打进了首屏 chunk（应按需加载）。

## 变更记录

- 2026-12-04：新建。

# 术语与编号表

| 项目 | 内容 |
|---|---|
| 地位 | 本仓库缩写、编号前缀与内部术语的**唯一解释处**（`DEV_STANDARD.md` 第 3.1 节）。PR、Issue、文档第一次出现时附一句说明或链接到本表 |
| 规则 | 不在本表里的缩写，不得出现在 PR / Issue 标题和“给审查人”一节；新造缩写先在本表登记（L0，随所在 PR 一起提交） |
| 来源 | 用户 2026-11-26 要求“缩写不是我定义的，得花很长时间对齐上下文”；见 [决定 2026-11-26-pr-readability](decisions/2026-11-26-pr-readability.md) |

## 1. 容易混淆的两组编号

| 写法 | 含义一 | 含义二 | 怎么写才不混 |
|---|---|---|---|
| L0～L3 / L0～L5 | **风险等级** L0～L3（改动风险，决定谁审批） | **记忆层** L0～L5（工作现场 … 内省发现） | 写“风险 L2”“记忆层 L2” |
| P0～P3 | **严重度** P0～P3（夜间评审发现的严重程度） | **实施阶段** P0～P3（集成流水线分期） | 写“严重度 P1”“阶段 P1” |

## 2. 编号前缀

| 前缀 / 写法 | 是什么 | 权威位置 |
|---|---|---|
| 第 N 线、`line:N` | 研发线编号（当前 8 条：第 0 线（宪章与设计）、第 1～7 线；原第 10 线 2026-12-05 并入第 2 线；第 7 线代码在 MOM-MCP 仓库） | [INTEGRATION_PLAN.md](INTEGRATION_PLAN.md)「研发线与近期汇合」 |
| 风险 L0～L3 | 改动风险等级：L0 文档、L1 普通业务代码、L2 核心状态与公共接口、L3 治理与 CI | `config/risk-policy.toml`；[DEV_STANDARD.md](../DEV_STANDARD.md) 第 6 节 |
| `severity:high/medium/low` | 派工 Issue 的紧急程度 | [决定 2026-11-25-dispatch-to-workstreams](decisions/2026-11-25-dispatch-to-workstreams.md) |
| CH-N / CH-P / CH-U / CH-G + 数字 | 产品宪章条款：N 方向、P 原则、U 体验、G 成长与边界（如 CH-G2c = G2 第 c 款） | [PRODUCT.md](PRODUCT.md) |
| INTENT-YYYY-NNN | 产品意图审查的一条发现（界面或行为偏离宪章） | `docs/review/product-intent/` 各基线报告 |
| UX-NN、UX-NN-In | 体验地图的一条用户旅程 / 旅程中的第 n 条约束 | [experience-map](experience-map/README.md) |
| UXFIX-字母 | 2026-11-25 派给第 1 线的界面修复卡旧称，现以 Issue 编号为准 | [决定 2026-11-25-dispatch-to-workstreams](decisions/2026-11-25-dispatch-to-workstreams.md) |
| E2E-*、RT-* | 测试用例编号：E2E 浏览器端到端、RT 运行时（Rust）测试。一个编号一个文件 | [testing/cases/](testing/cases/) |
| REQ-特性-NN | 特性档案里的一条需求 | `docs/features/<特性>/README.md` |
| R-YYYYMMDD-字母数字 | 夜间评审台账的一条发现（H/M/L 大致对应高/中/低） | `docs/review/findings.jsonl`；[REVIEW.md](../REVIEW.md) |
| 严重度 P0～P3 | 夜间评审发现的严重程度：P0 安全突破 … P3 文档偏差 | [REVIEW.md](../REVIEW.md) 第 4 节 |
| GR-层-名称 | 围栏登记表的一条围栏（如 GR-4-CI-BUDGET = 第四层“CI 耗时预算”） | [fencing/GUARDRAIL_REGISTRY.yaml](fencing/GUARDRAIL_REGISTRY.yaml) |
| 第 N 层（围栏） | 七层围栏：需求、知识、执行隔离、自动验证、AI 审查、分级审批、发布监控 | [fencing/README.md](fencing/README.md) |
| T0～T3 | CI 分层：T0 本地自检、T1 每个 PR 的快速检查、T2 合并前组合验证、T3 夜间全量 | [fencing/INTEGRATION_PIPELINE.md](fencing/INTEGRATION_PIPELINE.md) 第 5 节 |
| 阶段 P0～P3 | 集成流水线的实施分期 | 同上第 9 节 |
| W1～W6、D1～D9、F1～F7 | 第 6 线工作类别 / 可部署性检查项 / 故障注入项 | [testing/LOCAL_E2E.md](testing/LOCAL_E2E.md) |
| WP0～WP8 | 集成计划的工作包 | [INTEGRATION_PLAN.md](INTEGRATION_PLAN.md) |
| M0～M4 | World Adapter 里程碑（M3 只读接入、M4 写入） | [mom/WORLD_ADAPTER_PLAN.md](mom/WORLD_ADAPTER_PLAN.md) |
| 5.1、5.2a、5.2b、5.3 | 分层记忆特性的交付切片 | [features/conversation-memory/PLAN.md](features/conversation-memory/PLAN.md) |
| 记忆层 L0～L5 | 工作现场、会话摘要、历史记录、个人长期记忆、组织知识、内省发现 | [决定 2026-11-26-memory-layers-and-history](decisions/2026-11-26-memory-layers-and-history.md) |
| 接入程度五档 | 业务系统接入程度只用白话：无接入 / 只有文档 / 只读查询 / 实时事件 / 可写回；内部枚举 `access_mode`（`none`/`docs_only`/`read_only`/`evented`/`writable`）。**不用"接入 L0～L5"编号**（避免与风险等级、记忆层第三次撞名，D-05） | [mom/WORLD_ADAPTER.md](mom/WORLD_ADAPTER.md) §3.1 |
| `baseline-YYYYMMDD` | 夜间全量全绿后打的基线 tag，长程测试与走查基于它 | [fencing/INTEGRATION_PIPELINE.md](fencing/INTEGRATION_PIPELINE.md) 第 7 节 |

## 3. 内部术语

| 术语 | 白话解释 | 权威位置 |
|---|---|---|
| AgentDeck / AgentNexus 系列 | 产品名 AgentDeck，属于 AgentNexus 系列；旧名 AgentOne、AgentNexus。代码标识、目录、环境变量和配置字段仍用 `agentnexus`（如 `agentnexus_dlp`、`~/.agentnexus-node`），不是遗漏。MOM-MCP 等配套仓库统称宿主为“AgentNexus 系列（含 AgentDeck）” | [决定 2026-12-04-agentdeck-name-and-desk-modes](decisions/2026-12-04-agentdeck-name-and-desk-modes.md) D-63 |
| AI 桌面 | 产品唯一主入口：提问、委派、取证、审批都在这里 | [ai-desktop/DESIGN.md](ai-desktop/DESIGN.md) |
| C-Agent / O-Agent / S-Agent | 会话前台（接话的那个）/ 编排执行（派活的）/ 结果整合（汇总的） | [ai-desktop/DESIGN.md](ai-desktop/DESIGN.md) 第 6 节 |
| Decision Harness | 判断用户意图、关联任务、选路由的规则层 | [DESIGN.md](DESIGN.md) 第 5、9 节 |
| 执行组 | 一个任务分给多个 agent 执行时的分组与回退 | [DESIGN.md](DESIGN.md) 第 7 节 |
| 动作影响四级 | MOM 动作分级只用白话：只读 / 系统内部 / 写正式记录 · 需批准 / 生产变更请求；内部枚举 `action_impact`。**不用 W0～W3 编号**（D-10），且生产变更请求不设自动执行（D-09） | [mom/DESIGN.md](mom/DESIGN.md) §9.1 |
| 证据来源四档 | 每条证据的来源强弱：系统记录 · 精确关联 / 系统记录 · 只到批次或时间窗 / 文档 / 陈述或推断；内部枚举 `source_strength`。**不用 A～D 字母**（D-11）；与结论状态（已验证/有支撑/假设/未知）并存；与 RelOS 四词对齐 | [mom/DESIGN.md](mom/DESIGN.md) §8.1 |
| ACP / A2A / MCP | 接入外部 agent 的协议 / agent 之间委派的协议 / 给模型提供工具的协议 | [DESIGN.md](DESIGN.md) 第 8 节；[mcp/DESIGN.md](mcp/DESIGN.md) |
| A2UI | Google 发起的开源 Agent 界面协议：agent 用声明式数据描述界面，客户端用本地组件渲染；本项目只用它做会话界面的渲染层，模型不直接输出它 | [决定 2026-12-04-a2ui-render-layer](decisions/2026-12-04-a2ui-render-layer.md) |
| CNC | 数控机床（计算机数字控制的加工设备）；模拟车间 W-A、W-B 用 | [mom/SIM_SCENARIOS.md](mom/SIM_SCENARIOS.md) |
| DES | 仿真工厂（离散事件仿真） | [mom/DES_CLOSED_LOOP.md](mom/DES_CLOSED_LOOP.md) |
| 桌面模式 | 同一个桌面按职业切换的内容层（如 MOM 模式、开发流水线模式），不是第二个产品；身份、个人记忆、通用会话、Agent 接入和外发脱敏跨模式共享，业务数据、业务记忆、桌面布局和提醒预算按模式隔离 | [DESIGN.md](DESIGN.md) 第 0.7 节；[宪章](PRODUCT.md)第 1 节 |
| 模式包 | 一个桌面模式自带的部分：卡片模板（含批准卡）、界面组件目录（本模式的 ViewSpec 白名单与 A2UI 组件目录）、默认布局与用户定制布局、默认专业 Agent 与连接器、术语，以及本模式的业务对象与状态机（服务端模块，如 MOM 的案例、方案、动作账本）；壳、执行引擎等共用核心各模式共用 | [决定 2026-12-04-line0-bridge-split](decisions/2026-12-04-line0-bridge-split.md) D-64·1；[决定 2026-12-05-top-level-design-review](decisions/2026-12-05-top-level-design-review.md) D-95（加第六项） |
| ViewSpec | 对话里图表卡的数据描述：模型只输出这份描述，前端用固定的图表引擎渲染 | [contracts/view-spec.md](contracts/view-spec.md) |
| 运营频道 | 本人的一个固定会话，MOM 的重要事件以案例卡发到这里，可在这里追问和批准；不是多人频道 | [mom/OPS_DESK.md](mom/OPS_DESK.md)；[宪章](PRODUCT.md)第 3 节第 2 条 |
| 私聊 | 首页「为你关注」栏里的助理消息流；专业 Agent 主动想说的话署名后投递到这里，不打断当前会话 | [决定 2026-12-04-private-chat-delivery](decisions/2026-12-04-private-chat-delivery.md) |
| MOM | 制造运营管理：案例、方案、审批与动作记录 | [mom/DESIGN.md](mom/DESIGN.md) |
| SMT | 表面贴装（电路板贴片）生产；模拟车间 W-D | [mom/SIM_SCENARIOS.md](mom/SIM_SCENARIOS.md) |
| World Adapter | 统一访问“世界”（仿真工厂或真实工厂）的接口层 | [mom/WORLD_ADAPTER.md](mom/WORLD_ADAPTER.md) |
| MOM-MCP | 第 7、8 线维护的外部仓库：Mock MES、DES 模型包（第 7 线）与外部系统连接器（第 8 线） | [mom/MOM_MCP_ALIGNMENT.md](mom/MOM_MCP_ALIGNMENT.md) |
| Mock MES | MOM-MCP 提供的“模拟的源系统”（工单、库存、质量等），只经 World Adapter 读写；不是 MOM | [mom/MOM_MCP_ALIGNMENT.md](mom/MOM_MCP_ALIGNMENT.md) 第 1 节 |
| NexusOps | （已撤销，2026-12-05 D-101）原指“业务执行网关”；业务写入统一走案例卡 → World Adapter 执行，见[决定 2026-12-05-design-followups-d94-d99](decisions/2026-12-05-design-followups-d94-d99.md) | [ai-desktop/NEXUSOPS_REAL_WRITE_PLAN.md](ai-desktop/NEXUSOPS_REAL_WRITE_PLAN.md) |
| RelOS | 组织知识与关系库（设计中） | [DESIGN.md](DESIGN.md) 第 0.3 节 |
| DLP、外发脱敏 | 数据发往外部模型或工具前的敏感信息检查与脱敏 | [dlp/CONTRACT.md](dlp/CONTRACT.md) |
| 内省 | 系统从业务数据中自己找规律，产出“待核实”的发现 | [memory/INTROSPECTION_PLAN.md](memory/INTROSPECTION_PLAN.md) |
| convmem | “分层记忆与会话上下文”特性（conversation-memory）的简称 | [features/conversation-memory/README.md](features/conversation-memory/README.md) |
| 会话资料、资料块 | 每轮回答前由程序挑选、作为“数据”交给模型的背景材料 | 同上 |
| 风格卡 | 已确认的个人风格偏好，以一段固定格式附在回答提示里 | 同上 |
| 夹具（fixture） | 测试用的预置数据 | [testing/README.md](testing/README.md) |
| 影子审查 | CI 在 PR 上自动贴的风险等级与清单，只提醒不阻断 | [fencing/SHADOW_REVIEW.md](fencing/SHADOW_REVIEW.md) |
| 在制品 | 已开出、尚未合并的 PR | [fencing/INTEGRATION_PIPELINE.md](fencing/INTEGRATION_PIPELINE.md) 第 3 节 |
| 派工 Issue | 标签 `dispatch` + `line:N` 的任务卡；只挂主责线一个 `line:N` | [AGENTS.md](../AGENTS.md)“跨线分工” |
| `queued` 标签 | 派工单排队中：该线开着的单已满 5 张，等消化后再开始 | [决定 2026-11-25-dispatch-to-workstreams](decisions/2026-11-25-dispatch-to-workstreams.md) 第 11 条 |
| 堆叠 PR | 以别人尚未合并的分支为目标分支的 PR；本仓库禁止，PR 只合进 master | 同上第 12 条 |
| 公告单 | 标题“[各线通知]”、标签 `announcement` 的长期 Issue，不关闭、按月换新 | [决定 2026-11-25-dispatch-to-workstreams](decisions/2026-11-25-dispatch-to-workstreams.md) 第 10 条 |
| 总 Issue / 子 Issue | 一项跨线工作拆成按线的子 Issue，挂在一个总 Issue 下 | 同上 |

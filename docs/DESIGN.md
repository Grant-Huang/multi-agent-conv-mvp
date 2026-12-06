# AgentDeck 设计文档（AgentNexus 系列）

| 项目 | 内容 |
|---|---|
| 版本 | v1.3，2026-12-05：四份独立设计并入 0.2、7.8、9.6.1、9.7、13.2 节（D-82～D-86）；v1.2，2026-12-05：新增 0.7 节“桌面模式”（D-77～D-81）；v1.1，2026-12-05：第 0 节按宪章 v1.7～v1.9 同步（单人、改名 AgentDeck、桌面模式、MOM-MCP），只同步已定决定，不引入新设计（见 0.6 节）；v1.0：新增第 0 节"系统全景"（产品定位、分层架构、产品特性设计索引、文档地图）；第 1–17 节为执行引擎层的细节设计，内容沿用 v0.4，并按 2026-11-21 的代码修正过时处 |
| 日期 | 2026-11-21 |
| 状态 | 第 0 节对应宪章 v1.9（2026-12-04）；各特性的实现状态见 [0.3 节](#03-产品特性设计索引) |
| 核对基线 | 远端 `master` 的 `3e7bdeb` |

**怎么读**：产品定位、主轴、非目标和不能破的原则见 [产品宪章 PRODUCT.md](PRODUCT.md)（本文的上位文档）。然后读第 0 节，知道系统由哪几层组成、每个产品特性的设计写在哪里；要改执行引擎（对话、路由、规则、编排、agent、节点、日志）时再读第 1–17 节。第 1–17 节的编号和锚点保持不变，`AGENTS.md` 等文件引用的"第 10 节"仍然有效。

---

## 目录

0. [系统全景](#0-系统全景)
1. [一页看懂](#1-一页看懂)
2. [设计原则](#2-设计原则)
3. [怎么用](#3-怎么用)
4. [整体结构](#4-整体结构)
5. [一个请求的完整旅程](#5-一个请求的完整旅程)
6. [任务状态](#6-任务状态)
7. [执行者：agent 与执行组](#7-执行者agent-与执行组)
8. [节点：用其他电脑上的 agent](#8-节点用其他电脑上的-agent)
9. [模型调用：让小模型稳定输出](#9-模型调用让小模型稳定输出)
10. [日志与排查](#10-日志与排查)
11. [数据与接口](#11-数据与接口)
12. [配置一览](#12-配置一览)
13. [安全](#13-安全)
14. [测试](#14-测试)
15. [已知限制](#15-已知限制)
16. [后续计划](#16-后续计划)
17. [参考来源](#17-参考来源)

---

## 0. 系统全景

### 0.1 产品是什么

AgentDeck（AgentNexus 系列；旧名 AgentOne、AgentNexus）是**以人为单位的 AI 工作桌面**：一套部署可以支持多用户登录（本期不做），各用户的信息在 AgentDeck 层互不打通；用户从同一个桌面入口提问、委派、取证和审批；后台 agent 按确定的规则执行。桌面按**桌面模式**服务不同职业，制造业运营（MOM 模式）是第一个模式，下一个是开发流水线模式。MOM 模式下，业务动作经统一的 World Adapter 作用到仿真工厂（本仓 DES、MOM-MCP 的 Mock MES）或真实工厂（MES、ERP、设备），走"观察 → 提方案 → 人批准 → 执行 → 核验"的受控闭环；目标是接入真实工厂，模拟数据是演示与验证方式（宪章 v1.12）。桌面模式的设计见 [0.7 节](#07-桌面模式)。定位以[宪章](PRODUCT.md)第 1 节为准（v1.7～v1.9：[单人](decisions/2026-12-04-agentone-single-user.md)、[改名与桌面模式](decisions/2026-12-04-agentdeck-name-and-desk-modes.md)、[多模式定位](decisions/2026-12-04-line0-bridge-split.md) D-64）。

- **产品主轴只有一条：AI 桌面**（决定 61（AI 桌面），2026-11-20 用户确认，不做双轨）。系统分为**共用核心**和各模式的**模式包**（0.2 节）；MOM 与 World Adapter 是 MOM 模式包的业务后端，不是另一个产品（D-95）。桌面模式是同一桌面的内容层，不是第二个产品：身份、个人记忆、通用会话、Agent 接入和外发脱敏跨模式共享；业务数据、业务记忆、桌面布局和提醒预算按模式隔离（[D-64·2](decisions/2026-12-04-agentdeck-name-and-desk-modes.md)）。
- 2026-11-04 起实现的多 agent 对话调度 MVP（第 1–17 节）是**执行引擎层**，它的部件（Conversation、Router、Policy、Orchestrator、执行组、ACP 适配器、节点、日志诊断）都是引擎里的构件。
- 多 agent 执行、业务内省、个人记忆、外发脱敏等都是必要的产品特性，在 0.3 节逐项登记。
- 各研发线的职责以 [集成计划](INTEGRATION_PLAN.md)「研发线与近期汇合」表为唯一权威描述，本文只引用线号，不复述职责。
- 分工一句话：会话（含本人的固定会话“运营频道”和专业 Agent 的私聊）管沟通，任务（Task）管工作，业务对象（Business Object）管业务事实，agent 跨三者协调。

### 0.2 分层架构

系统分两部分（D-95，[决定 2026-12-05-top-level-design-review](decisions/2026-12-05-top-level-design-review.md)）：

- **共用核心**：所有模式共用的外壳、会话前台与决策、执行引擎、记忆与上下文、连接器与 Agent 接入、身份与审批模型、日志与事件。它不认识任何一个模式的业务对象。
- **模式包**：一个模式自带的卡片模板（含批准卡）、组件目录、布局、默认专业 Agent 与连接器、术语，以及**本模式的业务对象与状态机**（服务端模块）。MOM 模式包的业务后端就是 MOM、运营频道和 World Adapter。

**边界规则**（D-95）：

1. 业务对象只由所属模式包的服务端模块读写，共用核心不直接读写它的表。
2. 共用核心与模式包只经三类接口交互：身份与审批模型（[identity-and-approval](contracts/identity-and-approval.md)，批准卡在其第 7 节登记）、事件（[events-and-trace](contracts/events-and-trace.md)）、连接器与工具（[connector](contracts/connector.md)、MCP 能力目录）。
3. 模式包之间不互相调用，不读对方的业务数据（D-64·2）。

**现状偏离**：现有代码是按单一 MOM 场景长出来的，存在共用核心直接读 MOM 的地方（已核对的例子：业务内省直接读 MOM 引擎状态，`crates/runtime/src/introspect/source.rs` 的 `from_engine(&crate::mom::Engine)`）。这些不要求立即改；新代码按边界规则写，存量在 M2 抽通用框架（0.7.9 节）时逐项清理。

```mermaid
flowchart TB
    subgraph Core["共用核心（各模式共用）"]
        D["外壳：日常桌面 S1 / 分屏 S2 / 专注 S3<br/>会话 · 私聊 · 证据 · 历史 · 设置 · 模式名（部署时选定）"]
        C["交互与决策<br/>C-Agent 会话前台 · Router + Policy"]
        E["执行引擎（第 1–17 节）<br/>O-Agent 编排与执行组 · agent 适配器（内置 / Codex / ACP / 节点）· S-Agent 结果整合"]
        K["记忆与上下文（第 5 线）<br/>个人记忆 · 会话资料选材 · 业务内省"]
        IA["身份与审批模型<br/>人凭证与 agent 隔离 · 批准卡登记"]
        CX["连接器与 Agent 接入<br/>准入 · MCP 能力目录 · 外发脱敏"]
    end
    subgraph MOMP["MOM 模式包"]
        MU["卡片与布局<br/>运营频道 · 案例卡（批准卡）· 图表卡"]
        MB["业务后端<br/>MOM：案例 · 方案 · 审批 · 动作账本<br/>World Adapter：Observe · Propose · Execute · Confirm"]
    end
    subgraph DEVP["开发流水线模式包（未开工）"]
        DU["卡片与布局<br/>设计议题卡 · 决定草稿批准卡 · 派工单卡"]
        DB["业务后端<br/>议题 · 决定草稿（版本与失效）"]
    end
    subgraph World["MOM 的世界"]
        DES["DES 仿真工厂<br/>an-des-mcp"]
        MOCK["MOM-MCP（第 7、8 线）<br/>Mock MES · 外部系统连接器"]
        PRD["生产系统<br/>MES · ERP · 设备（未接）"]
    end
    GH["GitHub（只读）"]

    D --> C --> E
    E --> C
    K -. "有来源的资料" .-> C
    D --> MU
    D --> DU
    MU --> MB
    DU --> DB
    MB -- "批准卡登记 / 审批" --> IA
    DB -- "批准卡登记 / 审批" --> IA
    MB -- "事件" --> K
    MB --> DES
    MB --> MOCK
    MB --> PRD
    DB -. "只读连接器" .-> GH
    CX -.-> E
    CX -.-> MB
```

| 部分 | 层 | 职责 | 现有部件 | 权威设计 |
|---|---|---|---|---|
| 共用核心 | 产品外壳 | 桌面、工作区、会话（私聊）、助理、设置；所有用户入口；显示本部署的模式名 | `web/src/desktop/`、`crates/server/src/desktop_api.rs` | [ai-desktop/DESIGN.md](ai-desktop/DESIGN.md)；模式切换见 0.7 节 |
| 共用核心 | 交互与决策 | 每轮对话、意图判断、路由、确定性规则 | Conversation、Router、Policy | 本文第 5、9 节 |
| 共用核心 | 执行引擎 | 编排、执行组、agent 适配、节点、质检返工、结果整合 | Orchestrator、注册表、`crates/agents`、`crates/node`、Composer | 本文第 6–8 节 |
| 共用核心 | 记忆与上下文、业务内省 | 分层记忆及会话上下文选材；业务内省 | `runtime/src/session_materials.rs`、`runtime/src/introspect/` | [分层记忆特性档案](features/conversation-memory/README.md)、[业务内省](memory/INTROSPECTION_PLAN.md) |
| 共用核心 | 身份与审批模型 | 人凭证与 agent 隔离；批准的统一模型；批准卡登记 | `server/src/identity.rs`、`authz` | [identity-and-approval](contracts/identity-and-approval.md)；本文 [13.2 节](#132-服务端身份与权限的实施分期) |
| 共用核心 | 连接器与 Agent 接入 | Agent 与连接器的发现、配置、诊断、准入；外发脱敏。接入后的调度使用属“交互与决策”“执行引擎” | `runtime/src/admission.rs`、`agent_catalog.rs`、`agents/src/mcp.rs`、`tools/dlp-egress/` | 见 0.3 节对应行 |
| MOM 模式包 | 卡片与布局 | 运营频道、案例卡、图表卡、首页布局 | `web/src/desktop/`（MOM 相关卡片）、`server/src/mom_ops.rs` | [mom/OPS_DESK.md](mom/OPS_DESK.md)、[generative-ui](features/generative-ui/README.md) |
| MOM 模式包 | 业务后端 | 案例、方案版本、审批与动作记录（MOM 是权威来源）；统一世界访问 | `crates/runtime/src/mom/`、`crates/server/src/mom*.rs` | [mom/DESIGN.md](mom/DESIGN.md)、[mom/WORLD_ADAPTER.md](mom/WORLD_ADAPTER.md) |
| MOM 的世界 | — | 仿真工厂；Mock MES；生产系统 | `crates/des`、`crates/des-mcp`；MOM-MCP 仓库（第 7 线）；生产侧未接 | [mom/DES_CLOSED_LOOP.md](mom/DES_CLOSED_LOOP.md)、[mom/MOM_MCP_ALIGNMENT.md](mom/MOM_MCP_ALIGNMENT.md) |
| 开发流水线模式包 | 全部 | 设计议题、决定草稿批准、派工单只读视图 | 未开工 | 0.7 节 |
| 其他横切产品特性 | — | 见 0.3 节 | 见 0.3 节 | 见 0.3 节 |
| 工程治理（不是产品特性） | — | 围栏、CI 门禁、夜间评审与修复 | `tools/ci/`、`.github/` | [fencing/README.md](fencing/README.md)、[CI_GATES.md](CI_GATES.md)、`REVIEW.md`、`FIX.md` |

**角色与部件对照**（原 `docs/multi-agent-roles.md` 第 1 节；协作契约见 [7.8 节](#78-多-agent-分工与协作)）：

| 角色 | 对应部件 | 权威设计 | 负责线 |
|---|---|---|---|
| C-Agent（会话前台） | `runtime/src/conversation.rs`、回合控制器（TurnDecision 分派、会话锁、风险补齐） | 本文第 5 节；[7.8 节](#78-多-agent-分工与协作) | 4 |
| Decision Harness（意图/关联/路由） | `router.rs`、`policy.rs`、`prompts.rs` | 本文第 9 节；[7.8 节](#78-多-agent-分工与协作) | 4（资料注入由第 5 线提供，路由效果由第 4 线负责，以路由评测集共同验收） |
| O-Agent（编排与执行组） | `orchestrator.rs`、`registry.rs`、`crates/agents`、`crates/node` | 本文第 7 节；[7.8 节](#78-多-agent-分工与协作) | 4 |
| S-Agent（结果整合） | `composer.rs`、`report.rs`、任务结果与核验呈现 | 本文第 8 节 + **[7.8.3 节](#783-结果整合规则s-agent-权威规则)（权威规则）** | 4 |

接入侧（Agent 发现、配置、准入、握手、连接器标准）与资料注入（S4/S5 会话选材）归第 5 线，见[研发线表](INTEGRATION_PLAN.md)与 [workstream-realignment](decisions/2026-11-26-workstream-realignment.md) 第 7 项：「接进来归 5 线，怎么用归 4 线」。

### 0.3 产品特性设计索引

每个产品特性只有一个**权威设计**入口。状态口径：**已实现** / **部分实现** / **设计已确认**（未开工）/ **设计中** / **无设计**（还没有设计文档，待补）。状态以 [PLAN.md](PLAN.md) 和各计划文档的勾选为准，本表随之更新。

| 特性 | 层 | 负责线（职责见[集成计划](INTEGRATION_PLAN.md)） | 权威设计 | 计划与进度 | 主要代码 | 相关决策 | 状态（2026-11-24 核对 `e22208b`；单人化、AgentDeck、会话图表、MOM-MCP、桌面模式各行 2026-12-05 核对 `cee6aee9`） |
|---|---|---|---|---|---|---|---|
| AI 桌面外壳 | 外壳 | 1 | [ai-desktop/DESIGN.md](ai-desktop/DESIGN.md) | [ai-desktop/PLAN.md](ai-desktop/PLAN.md)、[MOCK_REGISTRY.md](ai-desktop/MOCK_REGISTRY.md)、[MIC_REAL_PLAN.md](ai-desktop/MIC_REAL_PLAN.md) | `web/src/desktop/`、`server/src/desktop_api.rs` | 61（AI 桌面）、66–69；[2026-11-21-ai-desktop-c2-gateway-attn](decisions/2026-11-21-ai-desktop-c2-gateway-attn.md)、[2026-11-21-ai-desktop-d-voice-handoff](decisions/2026-11-21-ai-desktop-d-voice-handoff.md)、[2026-11-23-ai-desktop-mic-real-plan](decisions/2026-11-23-ai-desktop-mic-real-plan.md)（待确认） | 部分实现：A、B1–B3、C1、C2、D（fixture）、M3 夹具收口；D 的真机 mic 首刀（T-75，#229）、可选远端 ASR stub（T-76）、双设备 D01（T-77）已合入，第二物理机另验；首页真实委派（#235/#238）、首页快照（T-82）、记忆持久化（T-78）、草稿上云（T-86）已合入；改名 AgentDeck 已合入（#702、#703）；单人化（去掉频道协作与共享范围、专业 Agent 主动意见发私聊）在做（#577） |
| 会话图表与定制桌面（内部名 NexusUI） | 外壳 | 1（4 配合展示决策） | [features/generative-ui](features/generative-ui/README.md)（服务 CH-U1、CH-U6、CH-U7、CH-P8） | 同左第 2 节分期 G0～G3 | `core/src/lib.rs`（`ChatCard`）、`web/src/desktop/DesktopHome.tsx` | [2026-12-04-generative-ui](decisions/2026-12-04-generative-ui.md) | G1 图表卡已落地（2026-12-05 对齐：渲染、本地切换、断网、降级共 9 条用例，见特性登记）；展示决策在真实会话里还没有调用方，对话改图和定制桌面未做。2026-12-04 登记时：G0 方案已定（[G0 取舍](decisions/2026-12-04-generative-ui-g0-choices.md)），第 4 线配合单 #604 已关闭；G1 图表卡片由 #603 交付 |
| 对话前台与派发 | 交互与决策 | 4 | 本文第 5、9 节 | [PLAN.md](PLAN.md) M4、FT | `runtime/src/conversation.rs`、`router.rs`、`policy.rs`、`prompts.rs` | 18–43 | 已实现 |
| 多 agent 执行与执行组 | 执行引擎 | 4 | 本文第 7 节 | — | `crates/agents`、`runtime/src/registry.rs`、`orchestrator.rs` | — | 已实现 |
| 多 Agent 分工与协作（权威协作设计） | 交互与决策 + 执行引擎 | 4 | 本文 0.2 节“角色与部件对照”、[7.8 节](#78-多-agent-分工与协作)（身份实施分期：[13.2 节](#132-服务端身份与权限的实施分期)） | 缺口分期见 [PLAN.md](PLAN.md)「多 Agent 分工：缺口与分期」（P1 已落地 #539；P2 身份 S1～S2b 已合并 #564/#591/#601，S3 PR #612 待审） | 见各角色行 | [workstream-realignment](decisions/2026-11-26-workstream-realignment.md)（#397） | 有效（2026-12-03 用户批准，按分期实施中） |
| 会话内 @ 指名专业 Agent | 交互与决策 | 4 | 本文 [9.7 节](#97-指名专业-agent-直接回答)（服务 D-08/D-08a：用户在任意会话 @ 专业 Agent 直接回答并署名） | 分期 M1～M3 见 9.7.3 节（**M1/M2 已落地**：解析/指名路由/租约首选（RT-MENTION-01～03）、轨迹与结论署名贯通（RT-MENTION-04，消息视图 answered_by）；M3 前端联调待做） | `runtime/src/conversation.rs`、`router.rs`、`registry.rs`、`mention.rs` | [2026-12-04-agentone-single-user](decisions/2026-12-04-agentone-single-user.md)（#590） | 有效（#625 批准合并）；M1 已落地 |
| 跨机器节点 | 执行引擎 | 4（执行）；5（接入） | 本文第 8 节 | — | `crates/node`、`runtime/src/nodes.rs` | — | 已实现（局域网明文 HTTP，见第 13 节） |
| 质检、返工与人工验收 | 执行引擎 | 4 | 本文第 7.6 节；[fencing/REVIEW_VERDICT_DESIGN.md](fencing/REVIEW_VERDICT_DESIGN.md)；[fencing/WP2_IMPLEMENTATION_PLAN.md](fencing/WP2_IMPLEMENTATION_PLAN.md) | [INTEGRATION_PLAN.md](INTEGRATION_PLAN.md) WP2 | `runtime/src/orchestrator.rs`、`policy.rs` | 59（围栏）；[2026-11-22-wp2-review-acceptance-plan](decisions/2026-11-22-wp2-review-acceptance-plan.md) | 部分实现：验收出口已合入（#215）；文案/E2E 见 WP2 |
| 任务拆分与模板并行 | 执行引擎 | 4 | 本文第 9.6 节；[fencing/WP4_IMPLEMENTATION_PLAN.md](fencing/WP4_IMPLEMENTATION_PLAN.md)；**[9.6.1 节](#961-模板来源发布快照匹配卡缺口回流)（模板来源：Data Collection 发布快照 / 匹配卡 / 缺口回流）** | [PLAN.md](PLAN.md) M4.3、INTEGRATION_PLAN WP4 | `runtime/src/template.rs`、`builtin_templates.rs`、`orchestrator.rs`、`store.rs` | [2026-11-22-wp4-task-split-template-plan](decisions/2026-11-22-wp4-task-split-template-plan.md)；[2026-12-04-prototype-review-outcomes](decisions/2026-12-04-prototype-review-outcomes.md)（#578） | **已实现（WP4）**：内置模板接入编排；RT-TPL-11～16 / E2E-TPL；模板来源=方案已批（#624），T1 注册表版本化已落地（RT-TPLSRC-01~03）；T2 匹配卡 / T3 晋升接口待做；不做动态 DAG / M4.4 |
| 研究报告与网页搜索 | 执行引擎 | 4 | 本文第 9.5 节；[tools/websearch/DESIGN.md](../tools/websearch/DESIGN.md) | [PLAN.md](PLAN.md) M2、M3 | `agents/src/report.rs`、`tools/websearch/` | — | 已实现 |
| MCP 能力目录与 General Harness | 执行引擎 | 4 | [mcp/DESIGN.md](mcp/DESIGN.md) | [mcp/PLAN.md](mcp/PLAN.md) | `agents/src/mcp.rs`、`agents/src/tools.rs` | — | 已实现首期（`GET /api/capabilities`） |
| 助手接入与管理（对话式） | 横切 | 5（接入、配置、诊断）；4（调度使用） | 无独立设计文档；目前在 [PLAN.md](PLAN.md)「AG」一节 | 同左 | `runtime/src/agent_catalog.rs`、`agent_config.rs`、`agent_diagnose.rs`、`agent_chat.rs` | 1–14、21、44、59（AG.4）、60 | 已实现；对话里管理助手默认关闭 |
| Agent 准入 | 横切 | 5 | 无独立设计文档；本文末尾附节 + 第 10.3、10.4 节 | — | `runtime/src/admission.rs`、`server/src/admission_api.rs` | — | 已实现；调用者身份认证未做 |
| 外发脱敏（DLP） | 横切 | 5 | [dlp/CONTRACT.md](dlp/CONTRACT.md)、[mcp/DLP_EGRESS_DEPLOYMENT.md](mcp/DLP_EGRESS_DEPLOYMENT.md) | [PLAN.md](PLAN.md)「DLP 外发脱敏」、[mcp/DLP_EGRESS_ENFORCEMENT_PLAN.md](mcp/DLP_EGRESS_ENFORCEMENT_PLAN.md) | `tools/dlp-egress/`、`agents/src/egress.rs` | 12、15–17、41、42（R-20261118-M2）、DECISIONS 第八节 D-n | 部分实现：只检查登记过的出口 |
| 业务内省 | 横切 | 5 | [memory/INTROSPECTION_PLAN.md](memory/INTROSPECTION_PLAN.md) | [PLAN.md](PLAN.md)「INT」、[INTROSPECTION_PLAYBOOK.md](memory/INTROSPECTION_PLAYBOOK.md) | `runtime/src/introspect/`、`server/src/introspection_api.rs` | 45、49、51–55、64、65 | 已实现 S0–S8；默认关闭 |
| 分层记忆与会话上下文（含个人画像、风格和组织 taste） | 横切 | 5 | [conversation-memory 特性档案](features/conversation-memory/README.md)（服务宪章 §3 第 4 条及 §5） | [第 5 线计划](features/conversation-memory/PLAN.md) | `runtime/src/session_materials.rs`（会话资料注入）、`conversation.rs`（挂接点）；个人记忆存于 `desktop_memories` | 45–48、50；[五线分工](decisions/2026-11-22-five-workstreams.md)；[5.1 验收与默认开](decisions/2026-11-23-convmem-s1-acceptance-and-default-on.md)；[5.2a 生命周期与隔离](decisions/2026-11-23-convmem-s2a-lifecycle-and-isolation.md)；[5.2b 风格生效闸门](decisions/2026-11-23-convmem-s2b-style-gate.md) | 部分实现：5.1 回答路径会话资料注入已实现并默认开启（REQ-01）；5.2a 个人记忆保存、撤回与按说话人隔离 + 5.2b 预览→确认→下一会话生效闸门（preference/style，独立风格卡）已实现（REQ-02）；共享知识与内省接入（REQ-03/04）未开始 |
| 组织知识（RelOS） | 横切 | 5 | [RelOS 设计草案](features/relos-knowledge/README.md)（待用户批准） | AI 桌面 C 阶段 | `server/src/mom_relos.rs`（仅 MOM 诊断调用） | — | 设计草案（#398） |
| 业务执行网关（NexusOps） | 横切 | 3 | [ai-desktop/NEXUSOPS_REAL_WRITE_PLAN.md](ai-desktop/NEXUSOPS_REAL_WRITE_PLAN.md)（方案草案，已退回） | — | — | [2026-12-05-design-followups-d94-d99](decisions/2026-12-05-design-followups-d94-d99.md) D-101 | **不再作为独立概念**（2026-12-05，D-101）：业务写入只走“案例卡 → World Adapter 执行 → 来源系统（MES 的 MCP）”，桌面任务需要业务写入时关联到 MOM 案例，批准仍在案例卡上做 |
| 日志与诊断 | 横切 | 4（第 2 线使用，第 1 线诊断界面） | 本文第 10 节 | — | `crates/observe` | — | 已实现 |
| MOM 案例、方案与审批 | 工业业务 | 3 | [mom/DESIGN.md](mom/DESIGN.md)、[mom/IMPLEMENTATION.md](mom/IMPLEMENTATION.md) | [mom/MOCK_REGISTER.md](mom/MOCK_REGISTER.md) | `runtime/src/mom/`、`server/src/mom.rs`、`server/src/bin/an-mom.rs` | DES-n | 已实现（模拟沙盘，未接生产） |
| 运营桌面与运营频道 | 工业业务 | 3（入口 1） | [mom/OPS_DESK.md](mom/OPS_DESK.md) | [PLAN.md](PLAN.md)「D0–D3」、[OPS_DESK_TASKS.md](mom/OPS_DESK_TASKS.md) | `runtime/src/mom/ops_desk.rs`、`server/src/mom_ops.rs` | 56–58、60 | 已实现 D0–D2；D3 并入 World Adapter M0 |
| World Adapter | 工业业务 | 3 | [mom/WORLD_ADAPTER.md](mom/WORLD_ADAPTER.md) | [mom/WORLD_ADAPTER_PLAN.md](mom/WORLD_ADAPTER_PLAN.md)、`mom/WA_M*_TASKS.md` | `server/src/mom_world_des.rs`、`mom_world_mock.rs`、`mom_world_prod.rs` | 61（World Adapter）、DES-31、DES-32；[M3-1 生产读服务层](decisions/2026-11-22-wa-m3-1-prod-read-service-layer.md)；[M4 写入门控](decisions/2026-11-23-wa-m4-write-entry-gates.md) | 部分实现：M0–M2 已准出；M3 桩数据准出（M3-0～M3-5），真实站点验收待办；M4 写入门控已冻结，未开工 |
| DES 仿真工厂与实验入口 | 世界 | 3 | [mom/DES_CLOSED_LOOP.md](mom/DES_CLOSED_LOOP.md)、[mom/DES_EXPERIMENT_OPS_SPLIT.md](mom/DES_EXPERIMENT_OPS_SPLIT.md) | 同上 | `crates/des`、`crates/des-mcp`、`server/src/mom_des_connector.rs`、`mom_sim.rs` | DES-n、62 | 已实现；实验入口随 World Adapter M0 交付 |
| 生产世界接入 | 世界 | 3 | [mom/WORLD_ADAPTER.md](mom/WORLD_ADAPTER.md) | World Adapter M3、M4（[WA_M3_TASKS.md](mom/WA_M3_TASKS.md)、[WA_M4_TASKS.md](mom/WA_M4_TASKS.md)） | `server/src/mom_world_prod.rs`（`/api/world/prod`，服务层桩数据） | 61（World Adapter） | 部分实现：只读接口以桩数据跑通（M3）；未接真实站点；写入未开工 |
| MOM-MCP 接入（Mock MES、DES 演进、外部连接器） | 世界 | 7（本仓宿主侧 3） | [mom/MOM_MCP_ALIGNMENT.md](mom/MOM_MCP_ALIGNMENT.md)（服务宪章第 3 节第 2 条、CH-P6、CH-P8、CH-G4） | 同左第 5、6 节 | MOM-MCP 仓库；本仓 `server/src/mom_world_*.rs` | [2026-12-04-mom-mcp-alignment](decisions/2026-12-04-mom-mcp-alignment.md) | 设计已定（2026-12-04 登记）：S0 文档对齐已完成（#682、#683 已关闭）；S1 Mock MES 世界接入在做（骨架 #701 已合入，主单 #684）；S2 轨迹对比待做（#685）；首个真实站点（Odoo）待用户批准 |
| 制造运营 AI 桌面（MOM 模式的桌面：首页、案例在 S1～S3 中打开、快速响应、运营分析、精益分析、缺口报告、实施者视图） | 外壳 + 工业业务 | 0（设计）；实现 1（界面）、3（MOM 与世界）、4（回答分档）、5（能力目录）、7（模拟车间）、8（来源字段覆盖） | [mom/MOM_DESK.md](mom/MOM_DESK.md)（服务宪章 v1.12 第 1 节、第 3 节第 1、2 条） | 同左第 11 节分期 P1～P5 | `web/src/desktop/`、`server/src/mom_ops.rs`、`runtime/src/mom/` | [2026-12-06-mom-desk-intent-and-gaps](decisions/2026-12-06-mom-desk-intent-and-gaps.md)、[2026-12-06-mom-desk-design](decisions/2026-12-06-mom-desk-design.md) | 设计已确认（2026-12-06），P1 待派单 |
| 工厂库与 Agent 辅助新建工厂（模拟世界总体框架） | 世界 | 7（本仓宿主侧 3，界面 1） | [mom/SIM_WORLD_FRAMEWORK.md](mom/SIM_WORLD_FRAMEWORK.md)、四个车间规格 [mom/SIM_SCENARIOS.md](mom/SIM_SCENARIOS.md)；界面细节 [mom/FACTORY_LIBRARY_UI.md](mom/FACTORY_LIBRARY_UI.md)；决定 [2026-12-05-factory-model-and-semantics](decisions/2026-12-05-factory-model-and-semantics.md) D-112～D-143（服务宪章第 3 节第 2 条、CH-P1、CH-P8、CH-U7） | 同左第 8、9 节（分期 F0～F4、工作包 SW-01～SW-14） | MOM-MCP 场景与设置流程；本仓 `server/src/mom_world_*.rs`、`web/src/desktop/` | 同左 | 设计中（2026-12-05 登记）：工厂模型唯一来源、预热快照与重置、Agent 辅助建厂已定；现有 5 个场景均未达演示要求（D-139），可演示标准 DQ-01～DQ-11 已定；四个车间 W-A～W-D，先通用内核与 W-A（D-144～D-151，取代 D-142）；设备损坏模型按累积损伤加正态寿命（D-152～D-161） |

桌面模式（含开发流水线模式）是产品的顶层结构，不作为特性登记在本表，设计见 [0.7 节](#07-桌面模式)。

“负责线”按 [INTEGRATION_PLAN.md](INTEGRATION_PLAN.md) 研发线表与 [决定 2026-11-26-workstream-realignment](decisions/2026-11-26-workstream-realignment.md) 填写；

助手接入管理、RelOS 仍待补独立权威设计（NexusOps 已于 2026-12-05 撤销，D-101），准入目前保留附节。

### 0.4 文档地图

| 想知道 | 看哪里 |
|---|---|
| 做什么产品、不做什么、不能破的原则 | [PRODUCT.md](PRODUCT.md)（产品宪章） |
| 系统全貌、某个特性的设计在哪 | 本节 |
| 跨特性必须一致的约定（身份与审批、状态与取消、事件与追踪） | [contracts/](contracts/README.md)（目前为草案） |
| 执行引擎怎么实现 | 本文第 1–17 节 |
| 现在做到哪一步 | [PLAN.md](PLAN.md)（总进度）；各特性的计划见 0.3 节"计划与进度"列 |
| 各模块怎么打通、黄金场景 | [INTEGRATION_PLAN.md](INTEGRATION_PLAN.md)；缺口分析 [feature-map/SYSTEM_GAPS.md](feature-map/SYSTEM_GAPS.md) |
| 为什么这样定 | 2026-11-21 起的新决策在 [decisions/](decisions/README.md)（一条一个文件）；更早的在 [DECISIONS.md](DECISIONS.md) |
| 原型、实验、调研 | [explore/](explore/README.md)（不作为设计依据） |
| 文档体系怎么整理 | [DOC_SYSTEM_PLAN.md](DOC_SYSTEM_PLAN.md) |
| 研发规范：需求→设计→实现→质量→版本怎么对齐、风险分级、授权、证据等级 | [DEV_STANDARD.md](../DEV_STANDARD.md)（唯一研发规范）；模板在 [spec/](spec/README.md) |
| 七层围栏、检查节奏、围栏现状与缺口 | [fencing/README.md](fencing/README.md)、[GUARDRAIL_REGISTRY.yaml](fencing/GUARDRAIL_REGISTRY.yaml)、[GAP_ANALYSIS.md](fencing/GAP_ANALYSIS.md) |
| 怎么测、验收用例、证据 | [testing/README.md](testing/README.md)、[testing/CASES.md](testing/CASES.md)、[feature-map/README.md](feature-map/README.md) |
| 界面设计原则 | [mom/UI_UX_PRINCIPLES.md](mom/UI_UX_PRINCIPLES.md) |
| 怎么用 | [manual/README.md](manual/README.md) |
| 工程规则与自检 | `AGENTS.md`、[DEV_STANDARD.md](../DEV_STANDARD.md)、[fencing/PREFLIGHT.md](fencing/PREFLIGHT.md)、[CI_GATES.md](CI_GATES.md) |
| 评审与修复 | `REVIEW.md`、`FIX.md`、`docs/review/`、`docs/fix-plans/` |

### 0.5 文档规则

1. **分层与改动门槛。** 产品宪章（[PRODUCT.md](PRODUCT.md)）和共享契约（[contracts/](contracts/README.md)）是刚性层，改动要用户确认；特性设计、计划、探索区走普通 PR。详见 [decisions/2026-11-21-doc-layers.md](decisions/2026-11-21-doc-layers.md)。
2. **一个特性一个权威设计。** 新特性先在 0.3 节登记一行，并写明为宪章哪一条服务，再写设计；设计文档开头写明状态和核对基线；跨特性的约定引用契约，不自己重新定义。
3. **三类内容各归一处。** 设计写"是什么、怎么做"；进度只勾在 PLAN 或该特性的计划文档里；"为什么这样定"只记在决策（[decisions/](decisions/README.md)）。
4. **本文第 1–17 节的编号不改。** 多处文档和 `AGENTS.md` 按编号引用（例如第 10 节的事件名）。新增内容放进 0.3 节对应特性的文档，不在这里加新的大节。
5. **顶层设计不另起文件。** 属于系统结构或某一层的设计（如桌面模式、多 Agent 分工、身份实施分期），直接写在本文对应节（第 0 节或第 1–17 节的小节）；只有可独立交付、有自己需求与验收的产品特性才在 `docs/features/<id>/` 建档案。依据：[决定 2026-12-05-merge-top-level-designs](decisions/2026-12-05-merge-top-level-designs.md)。

### 0.6 设计演进简史

| 日期 | 变化 | 依据 |
|---|---|---|
| 11-04～05 | 多 agent 对话调度 MVP（v0.1→v0.4）：前台、路由、规则、编排、执行组、节点、日志诊断 | 本文第 1–17 节 |
| 11-06～17 | 加入制造业务场景：MOM 沙盘（插单、客诉）；自研 DES 仿真并做闭环、审核与批量实验 | [mom/DESIGN.md](mom/DESIGN.md)、[mom/DES_CLOSED_LOOP.md](mom/DES_CLOSED_LOOP.md) |
| 11-16～19 | 产品特性扩展：对话式接入助手、前台提速实验、外发脱敏、业务内省、工程围栏 | DECISIONS 1–55 |
| 11-18 | 发现三块系统互不连通，定打通计划和 6 个黄金场景；会话、MOM 案例卡、运营频道打通第一步 | [SYSTEM_GAPS.md](feature-map/SYSTEM_GAPS.md)、[INTEGRATION_PLAN.md](INTEGRATION_PLAN.md)、决定 56–58 |
| 11-20 | 方向收敛：只做组织级 AI 桌面；World Adapter 统一世界访问；仿真实验与运营入口分开 | 决定 61（AI 桌面）、61（World Adapter）、62 |
| 11-21 | 本文改为"系统全景 + 执行引擎细节"两部分；文档分层（宪章、共享契约、特性设计、计划、探索区） | [decisions/2026-11-21-design-overview.md](decisions/2026-11-21-design-overview.md)、[decisions/2026-11-21-doc-layers.md](decisions/2026-11-21-doc-layers.md) |
| 11-25～26 | 定位改为通用组织桌面、制造业为差异化；体验与成长原则；记忆分层；研发线重组 | 宪章 v1.4～v1.6；[workstream-realignment](decisions/2026-11-26-workstream-realignment.md) |
| 12-05 | 顶层设计复盘：架构改为“共用核心 + 模式包”，模式包加业务对象；人凭证与 agent 隔离提前到桌面模式之前；第 1 节过时内容修正 | 宪章 v1.10；[决定 2026-12-05-top-level-design-review](decisions/2026-12-05-top-level-design-review.md) |
| 12-04 | 改为单人应用；改名 AgentDeck（AgentNexus 系列）；桌面模式；会话图表（NexusUI）；MOM-MCP 对齐 | 宪章 v1.7～v1.9；[agentone-single-user](decisions/2026-12-04-agentone-single-user.md)、[agentdeck-name-and-desk-modes](decisions/2026-12-04-agentdeck-name-and-desk-modes.md)、[line0-bridge-split](decisions/2026-12-04-line0-bridge-split.md)、[generative-ui](decisions/2026-12-04-generative-ui.md)、[mom-mcp-alignment](decisions/2026-12-04-mom-mcp-alignment.md) |
| 12-05 | 第 0 节按宪章 v1.9 同步；新增 0.7 节“桌面模式”（D-77～D-81）；多 Agent 分工、@ 指名、模板来源、身份实施分期四份独立文件并入 0.2、7.8、9.7、9.6.1、13.2 节（D-82～D-86） | [决定 2026-12-05-merge-top-level-designs](decisions/2026-12-05-merge-top-level-designs.md) |

### 0.7 桌面模式

桌面模式是产品的顶层结构：同一个桌面、同一套共用核心（0.2 节），每套部署按工作类型选定一个模式包（卡片、布局、专业 Agent、术语和本模式的业务对象）；换模式要改部署配置（D-94）。现有功能全部属于 MOM 模式；下一个是开发流水线模式。本节是桌面模式的唯一权威设计。

| 项目 | 内容 |
|---|---|
| 状态 | 设计已确认（2026-12-05 用户批准，[决定 2026-12-05-desk-modes-design-and-approval](decisions/2026-12-05-desk-modes-design-and-approval.md)，D-77～D-81）；同日按 D-94“一套部署只用一种模式”简化（[决定 2026-12-05-design-followups-d94-d99](decisions/2026-12-05-design-followups-d94-d99.md)，D-105：撤销运行中切换与按模式隔离，REQ-desk-modes-03、04 撤销，D-81 已取代）；未开工 |
| 服务宪章 | [PRODUCT.md](PRODUCT.md) 第 1 节、第 3 节第 1、2 条 |
| 核对基线 | 远端 master 的 `74fea5d1`（2026-12-05）；代码里还没有“模式”概念 |
| 负责线 | 设计：第 0 线；实现线待定 |
| 登记表 | 实现开工时登记 `docs/testing/features/desk-modes.yaml`（登记表要求 `sources` 非空） |

#### 0.7.1 意图

AgentDeck 以人为单位（多用户登录本期不做），一个人可能有几类工作：制造业运营、开发与实施……每类工作需要不同的卡片、布局、专业 Agent 和术语。桌面模式让同一套产品按工作类型部署成不同的桌面，而不是为每类工作做一个产品；同一个人如果两类工作都做，就用两套部署（D-94）。

**不做什么**：

- 不做第二个产品或第二套一级导航（宪章第 3 节第 1 条）。
- 不先做通用模式框架：先把开发流水线模式作为第二个具体模式做出来，再从 MOM 和开发两个实例里抽出共性（D-64·5）。
- 不做多人：不同模式服务的是同一个人的不同工作，不是不同用户（宪章第 4.1 节）。
- 不在界面上切换模式，不在同一套部署里同时运行两个模式（D-94）。

#### 0.7.2 需求

全部为**提出**状态，来自已确认的决定；用例在实现开工前登记。

| 编号 | 需求 | 验收标准 | 状态 | 来源 |
|---|---|---|---|---|
| REQ-desk-modes-01 | 当前模式始终可见，由部署配置选定 | Given `config.toml` 里 `[desktop] mode` 为某个模式 When 打开桌面 Then 在固定位置看到该模式名，首页加载该模式包；界面上没有切换入口；配置值未知时服务启动失败并报出合法取值（不静默回退，CH-P3） | 提出（2026-12-05 按 D-94 改写） | D-64·2；D-94 |
| REQ-desk-modes-02 | 一套部署只加载一个模式包 | 共用核心（身份、个人记忆、会话、Agent 接入、外发脱敏）在各模式行为相同；一套部署里只出现所选模式的业务对象、卡片与布局 | 提出（2026-12-05 按 D-94 改写） | D-64·2；D-94 |
| REQ-desk-modes-03 | （已撤销，D-94：不做运行中切换） | — | 已撤销 | D-105 |
| REQ-desk-modes-04 | （已撤销，D-94：一套部署一种模式，会话不需要模式标签；记忆分界规则 D-98 等第二个模式上线后再实现，D-106） | — | 已撤销 | D-105、D-106 |
| REQ-desk-modes-05 | 批准只在本模式的批准卡上做 | 批准动作只能从该动作所属模式的批准卡发出；在别的模式、在普通对话里、由 agent 都不能批准 | 提出 | D-64·3；宪章第 3 节第 2 条 |
| REQ-desk-modes-06 | 模式包 | 每个模式的卡片模板、界面组件目录、布局、默认专业 Agent 与连接器、术语成套提供；壳和执行引擎共用 | 提出 | D-64·1 |

#### 0.7.3 模式包：两个实例对照

D-64·1 定了模式包包含五样东西，D-95 加了第六样“业务对象与状态机”。下表把现有的 MOM 模式按这六样盘点出来，并写出开发流水线模式首期的内容。**不抽象成通用框架**（D-64·5），两列分别实现。

| 组成 | MOM 模式（现有，盘点） | 开发流水线模式（首期） | 相关契约 |
|---|---|---|---|
| 卡片模板（含批准卡） | 运营频道的案例卡（业务写的批准卡，[mom/OPS_DESK.md](mom/OPS_DESK.md)）；桌面审批网关卡（任务级动作，`/api/desktop/v1/approvals/*`）；图表卡 | 设计议题卡（议题、讨论摘要、引用的权威文件）；**决定草稿批准卡**（批准一份决定草稿）；派工单卡（只读，链接到 GitHub Issue） | [identity-and-approval](contracts/identity-and-approval.md)；[view-spec](contracts/view-spec.md) |
| 界面组件目录 | ViewSpec 白名单与 A2UI 组件目录（[view-spec.md](contracts/view-spec.md)） | 首期沿用通用目录，不新增图表类型 | view-spec |
| 布局 | MOM 模式预设布局：为你关注、厂况、事项、分析快照（[mom/MOM_DESK.md](mom/MOM_DESK.md) 第 5.2 节，D-171）；现状仍是通用三栏（[layout-spec.md](contracts/layout-spec.md) 第 2 节） | 一份独立布局：设计议题、待批准的决定草稿、各线派工单 | layout-spec |
| 默认专业 Agent 与连接器 | World Adapter（本仓 DES、MOM-MCP 的 Mock MES）；RelOS | 设计 agent（只读仓库，D-62 P1 准入条件）；GitHub 只读连接器 | [connector](contracts/connector.md) |
| 术语 | [GLOSSARY.md](GLOSSARY.md) 的 MOM、World Adapter、案例卡等 | 研发线、派工单、决定、风险等级 | — |
| 业务对象与状态机（D-95） | MOM：案例、方案版本、审批、动作账本（`crates/runtime/src/mom/`）；World Adapter 的世界绑定与执行记录 | 议题；决定草稿及其版本与失效判断（批准卡登记见契约第 7 节）；派工单只读，不在本地保存状态 | identity-and-approval 第 7 节；events-and-trace |

#### 0.7.4 共用与专属（2026-12-05 按 D-94 改写）

| 类别 | 内容 | 做法 |
|---|---|---|
| 共用核心 | 身份、个人记忆（偏好与风格）、会话、Agent 接入、外发脱敏 | 各模式代码相同，不带模式标签 |
| 模式专属 | 业务数据（MOM 案例、方案、动作记录；开发模式的议题与决定草稿）、业务记忆（工厂知识、仓库知识）、桌面布局、提醒预算 | 一套部署只有所选模式的这些数据，不需要模式标签或按模式过滤 |
| 换模式 | 改部署配置后重启 | 首期约定换模式使用新的数据目录（等于新部署）。同一数据目录改换模式时旧数据怎么处理、记忆是否需要模式标签，等第二个模式上线、确有需要时再定（D-98、D-106） |

原 0.7.4 节的“会话带模式标签、通用会话跨模式打开”（D-81）与“按模式过滤”已撤销（[决定 2026-12-05-design-followups-d94-d99](decisions/2026-12-05-design-followups-d94-d99.md)）。

#### 0.7.5 模式选择（部署配置，D-105）

1. 配置项：`config.toml` 已有的 `[desktop]` 段（`crates/runtime/src/config.rs` `DesktopSection`）新增 `mode` 字段，取值 `"mom"`（MOM 模式）或 `"dev_pipeline"`（开发流水线模式，M1 起可用）；缺省为 `"mom"`，与现有部署兼容。这是 `config.toml` 公开接口的新增字段，由第 0 线设计，实现线不得改名或改取值。
2. 取值未知、或所选模式尚未实现时，服务启动失败并报出合法取值，不静默回退到别的模式（CH-P3）。
3. 改值后重启生效；运行中不切换。
4. 当前模式名显示在桌面固定位置（不在栏目区，不受布局定制影响；对应 layout-spec L1 的“系统固定位”）。
5. 运营频道只在 MOM 模式显示（D-80）。

#### 0.7.6 开发流水线模式首期：设计讨论

首个场景就是 D-62 的设计讨论（D-64·4），即 D-62 P1 试点。

```mermaid
sequenceDiagram
    participant U as 用户本人
    participant D as 设计 agent（只读）
    participant B as 第 0 线（桥）
    participant G as GitHub
    U->>D: 在开发模式会话里 @ 设计 agent 提议题
    D-->>U: 带引用的分析与方案（读仓库，不写）
    B->>U: 决定草稿批准卡（草稿全文 + 版本）
    U->>B: 在批准卡上批准 / 退回
    B->>G: 决定文件入库（PR）、拆派工单
    G-->>U: 派工单卡（只读）显示进度
```

- GitHub 是执行权威，开发模式只负责看、讨论和批准（D-62“简单设计”）。首期**只读 GitHub**：开发模式不建 Issue、不开 PR；决定草稿由第 0 线入库、拆单（D-78）。
- 准入条件（D-62 分期 P1 与 D-64·7）：#577 的 `@` 前端完成；#426 的 24 小时测试通过；#669/#673 不稳定用例消除；#603 的 A2UI 渲染层可用；桥在 Mac 上运行；设计 agent 只读权限配好。
- 开发模式不可用时，退回由云端会话做桥（D-62）。

#### 0.7.7 引用的共享契约

| 契约 | 条目 | 怎么满足 |
|---|---|---|
| identity-and-approval | A1～A3 | 各模式的批准卡都绑定操作者、版本、有效期；一次批准只消费一次 |
| identity-and-approval | B1、B3 | 批准只接受人的浏览器凭证；授权入口 = 本模式的批准卡（B3，2026-12-05 改写） |
| identity-and-approval | B5～B8 | 谁批准、批准哪个版本、何时失效、如何追溯；开发模式的决定草稿批准卡按 B6～B8 登记版本、失效条件和去向（D-77） |
| identity-and-approval | A7 | 不涉及：一套部署一种模式，不需要按模式过滤（D-94） |
| layout-spec | L1、L2 | 模式名放系统固定位；浮动会话框不动 |
| view-spec | 全部 | 各模式从自己的白名单里选组件 |
| connector | K1～K5 | GitHub 只读连接器按连接器契约接入 |

#### 0.7.8 实现与质量

未开工。模式包首期直接写在代码里，每个模式一组固定的卡片、布局和默认 Agent，不做可加载的配置包（D-79）。按 D-64·7，开发模式排在核心能力之后；先登记用例，再按 0.7.9 节的顺序拆派工单。

- 用例：待登记（REQ-desk-modes-01、02、05、06 各至少一条 E2E；03、04 已撤销）。
- 证据：无。
- 不需要给现有数据补模式标签，不改 `store.rs`（D-94 后撤销原“数据迁移”缺口）。

#### 0.7.9 分期

| 期 | 内容 | 准入 |
|---|---|---|
| M0 | 部署配置项 `[desktop] mode` 与模式名显示（0.7.5 节）；现有内容全部归 MOM 模式；不做切换入口与数据迁移 | 契约 B5～B8 第 1、3、4 线会签完成（2026-12-05 已满足）；13.2 节 S4a（人凭证与 agent 隔离最小版）已合并（D-93） |
| M1 | 开发流水线模式首期（0.7.6 节）：设计议题卡、决定草稿批准卡、派工单卡；独立布局 | D-64·7 与 D-62 P1 的准入条件 |
| M2 | 从两个实例中抽出通用模式框架（D-64·5） | M1 连续使用两周（与 D-62 P2 准入一致） |

---

## 1. 一页看懂

> 第 1–17 节是**执行引擎层**（共用核心的一部分，见 0.2 节）的细节设计：2026-11-05 的 v0.4 内容，2026-11-21、2026-12-05 两次按代码修正过时处。产品全貌见第 0 节。第 1–17 节里的“AgentNexus”指执行引擎的服务进程（产品属 AgentNexus 系列，产品名是 AgentDeck，代码标识里的 `agentnexus` 不变）。

把执行引擎想象成一个小团队：

| 团队里的角色 | 系统里的组件 | 做什么 |
|---|---|---|
| 前台 | **Conversation** | 跟你对话。简单问题直接答；说不清楚就追问；需要干活就交给调度；干完了把结果讲给你听 |
| 调度员 | **Router** | 判断这件事属于哪一类：一般事务（general）、写代码（coding）、审查（reviewer） |
| 规章制度 | **Policy / Risk Engine** | 固定规则，不靠模型判断：有没有人能做？风险高要不要先审批？做完要不要质检？模型风险只是建议，规则只能升高不能降低（见 `docs/fencing/PRODUCT_FENCES.md`） |
| 干活的人 | **agent** | 真正执行的程序：内置的、本机的 Codex / opencode / Hermes，或者**另一台电脑**上的 agent |
| 小组 | **执行组** | 同一类工作可以安排几个同类型的 agent：一个主力，其余待命，忙不过来时分担 |
| 质检 | **Reviewer** | 独立检查结果，只给意见，最后的状态由规则决定 |
| 分公司 | **节点** | 装在另一台电脑上的小程序（`an-node`），让那台电脑上的 agent 也能接活 |
| 工作日志 | **日志与诊断** | 每一步都有记录，出了问题能按编号查到原因 |

一句话：**你只跟前台说话；后面谁来做、在哪台电脑上做、做得对不对，系统按规则安排，并且全程有记录。**

### 引擎 MVP 当初要验证的问题（2026-11-05，保留作历史对照）

| # | 问题 | 怎么验证 |
|---|---|---|
| G1 | 本地小模型能不能稳定地判断"要不要派活、派给谁" | 结构化输出 + 自动重试 + 评测工具 `an-eval` |
| G2 | 一套接口能不能同时接内置 agent、本机外部 agent、其他电脑上的 agent | 统一的 `AgentAdapter` 接口 |
| G3 | "agent 说做完了"和"真的做对了"能不能分开 | Policy 决定是否质检，Reviewer 独立审查，不通过就返工 |
| G4 | 用户只面对一个入口，后台进度看得见 | Conversation 统一交付，任务进度实时推送到界面 |
| G5 | Rust 后端 + TS 前端是否可行 | 已实现，前后端类型自动同步 |
| G6 | 新手接入新 agent 是否足够简单 | 本机自动发现；其他电脑运行一条命令 + 输入配对码 |
| G7 | 出了问题能不能快速、自动地定位 | 统一事件名和错误码的 JSON 日志 + 诊断接口 |

### 引擎目前还不做的（2026-12-05 按代码核对）

| 不做 | 说明 |
|---|---|
| 运行中任务的断点续跑 | 重启后只把未起跑的单任务重新排队；运行中、质检中的任务置为失败（第 6 节末尾）；完整续跑按 WP7 分期 |
| 动态任务拆分（运行时生成 DAG） | 已有按内置模板的拆分与并行（第 9.6 节，WP4）；动态 DAG 与 M4.4 不做 |
| 多用户 | 本期按一个用户实现；将来多用户登录时各用户互不打通（宪章第 1 节 v1.12），人与人的协作不做（第 4.1 节）；身份层目前只用于区分人和 agent（13.2 节） |
| Slack 等其他入口、跨互联网的节点连接、模型微调 | 未排期 |
| 动态安装 MCP 工具、二进制产物 | 未实现；配置式 MCP 工具接入见 [mcp/DESIGN.md](mcp/DESIGN.md) |

长期记忆已部分实现（个人记忆与会话资料注入），见[分层记忆特性档案](features/conversation-memory/README.md)。

---

## 2. 设计原则

1. **模型负责理解，程序负责决定。** 模型给出的判断（比如风险高低）只是建议；能不能执行、要不要审批、要不要质检，由固定规则决定。
2. **用户只面对一个入口。** 执行的 agent 把结果交回会话前台，由前台交付（"Agents as Tools"）；执行的 agent 不在用户当前会话里主动插话。例外按宪章 CH-P2（2026-12-04 修订）：用户在会话里 @ 某个专业 Agent 时，由它直接回答并署名（9.7 节）；它主动想说的话经统一提醒管道送到私聊。
3. **出错就报错，不悄悄换人。** agent 执行失败时如实告诉用户（带错误码），不会自动找别的 agent 重做。原因：失败的任务可能已经改了一半文件，换人重做可能把事情弄得更糟，也会掩盖问题。
4. **只用明确指定的人。** 执行组的成员必须在配置里写明，而且必须是同一类型。系统不会根据"能力描述"自己去找别的 agent 顶上。
5. **本机的事在本机做。** 另一台电脑上的 agent，由那台电脑上的节点负责启动、限制权限、收集改动证据，AgentNexus 只收结果。
6. **所有状态由 AgentNexus 自己保存。** 任务、结果、事件都写进数据库，不依赖任何 agent 的内存。
7. **每一步都可追查。** 日志里每条记录都有固定的事件名，出问题时带错误码，并关联到具体的会话、任务、agent、节点。

### 参考了哪些开源框架

参考《来自工业界的多 Agent 框架最全细节对比》（2025-08-28）中的 7 个框架，只借鉴做法，不引入框架本身（它们以 Python 为主）：

| 来源 | 借鉴了什么 | 在本项目中 |
|---|---|---|
| OpenAI Agents SDK | 主 agent 保留对话控制权，其他 agent 当工具用 | Conversation 统一交付 |
| LangGraph | 状态持久化 | 任务状态全部写数据库 |
| Pydantic AI | 强制结构化输出 + 出错重试 | 所有模型决策都是 JSON，不合格就带着错误原因重试 |
| CrewAI / Agno | 角色 + 能力描述 | 能力卡片 `AgentCard` |
| AutoGen | 多 agent 群聊 | **不借鉴**：成本高、难控制 |

---

## 3. 怎么用

### 3.1 只用这台电脑

```bash
cp config.example.toml config.toml        # 改一下本地模型地址
cd web && npm install && npm run build && cd ..
cargo run --release --bin agentnexus
```

打开 http://127.0.0.1:8787 。本机装了 opencode / Hermes / pi-acp 的话，启动时会被**自动发现**，左下角能看到。

### 3.2 用另一台电脑上的 agent（节点）

假设 Hermes 装在另一台电脑上（macOS、Linux、Windows 都可以）：

1. **在那台电脑上**运行节点程序：
   ```bash
   an-node
   ```
   它会显示：
   ```
   AgentNexus 节点已启动
    名称：Office-PC（node-b82c…）
    地址：http://192.168.1.23:7788
    agent：
      ✓ hermes（Hermes Agent，角色 general，并发 1）
    配对码：757 563（10 分钟内有效，在 AgentNexus 的「节点」页输入）
   ```
2. **在 AgentNexus 界面**打开右侧「节点」页。同一局域网里的节点会自动出现；输入配对码，点「配对」。
3. 完成。那台电脑上的 Hermes 会以 `hermes@office-pc` 的名字出现在 agent 列表里。

如果网络不允许自动发现（有些公司网络会屏蔽），在「节点」页的「按地址添加」里填地址和配对码即可。

### 3.3 安排执行组（可选）

想让两台电脑上的 Hermes 一起分担 general 类工作：

```toml
[agents.assign]
general = ["hermes@office-pc", "hermes@mac-mini"]
```

第一个是主力，第二个待命。主力正在忙（达到它的并发上限）时，新任务交给待命的；都在忙就排队。详见第 7 节。

### 3.4 出问题了怎么办

1. 打开界面右侧「诊断」页：能看到模型是否连通、每个执行组的成员和状态、最近的问题和错误码。
2. 点「复制诊断信息」，把内容贴给 AI 或开发者。
3. 需要更多细节时，看 `logs/agentnexus.jsonl.<日期>`（节点的在 `~/.agentnexus-node/logs/`），按任务编号过滤即可还原完整过程。详见第 10 节。

---

## 4. 整体结构

### 4.1 组件图

```mermaid
flowchart TB
    UI["网页界面<br/>React + TS"] -- "发消息 / 配对节点" --> API
    API -- "实时进度（SSE）" --> UI

    subgraph Server["AgentNexus（Rust，一个进程）"]
        API["HTTP 接口"]
        CONV["Conversation<br/>前台"]
        ROUTER["Router<br/>调度（模型）"]
        POLICY["Policy<br/>规章（规则）"]
        ORC["Orchestrator<br/>派活 / 质检 / 返工 / 取消"]
        REG["注册表 + 执行组<br/>分配 agent、排队"]
        NM["节点管理<br/>发现 / 配对 / 心跳"]
        LOCAL["本机 agent<br/>内置 General / Reviewer<br/>Codex CLI / ACP agent"]
        REMOTE["远程 agent<br/>（代理节点上的 agent）"]
        DB[("SQLite")]
        LOG["日志与诊断"]
    end

    subgraph NodeBox["另一台电脑"]
        NODE["an-node 节点"]
        NA["opencode / Hermes …"]
    end

    API --> CONV --> ROUTER --> POLICY --> ORC --> REG
    REG --> LOCAL & REMOTE
    NM --> REG
    REMOTE -- "HTTP（局域网）" --> NODE -- "ACP（本机）" --> NA
    NM -. "mDNS 发现 / 心跳" .-> NODE
    CONV & ORC & NM --> DB
    LOCAL & ROUTER & CONV -. "OpenAI 兼容接口" .-> LLM["本地模型<br/>llama.cpp"]
```

### 4.2 谁负责什么

| 问题 | 负责的组件 | 用不用模型 |
|---|---|---|
| 这句话要不要派活？说清楚了吗？ | Conversation | 用 |
| 这件事属于哪一类？ | Router | 用 |
| 能不能做、要不要审批、要不要质检？ | Policy | 不用 |
| 具体由哪个 agent 做、忙了怎么办？ | 注册表 + 执行组 | 不用 |
| 派活、收结果、组织质检和返工、取消 | Orchestrator | 不用 |
| 真正干活 | agent | 视 agent 而定 |
| 结果对不对？ | Reviewer 给意见，规则定状态 | 用 / 不用 |
| 把结果讲给用户 | Composer（Conversation 的一部分） | 用（失败时退回固定模板） |

### 4.3 代码结构

```
crates/
  core/      公共数据结构、错误码、节点协议（不依赖任何具体实现）
  observe/   日志与诊断（AgentNexus 和节点共用）
  llm/       模型调用：结构化输出、重试、后端与槽位调度
  agents/    各种 agent：内置 General / Reviewer、Codex、ACP、远程（节点）；工具、MCP 客户端、外发检查守卫
  runtime/   Conversation、Router、Policy、Orchestrator、注册表与执行组、节点管理、数据库；
             另含 mom/（MOM 引擎、运营桌面、DES 远程连接）、introspect/（业务内省）、admission.rs（准入）、
             agent_*.rs（助手接入与管理）、template.rs 与 builtin_templates.rs（任务拆分模板，WP4）、
             session_materials.rs（会话资料注入，分层记忆 5.1）
  des/       DES 仿真内核（不依赖其他 crate）
  des-mcp/   模拟工厂：把 DES 以 MCP（stdio）提供，程序 an-des-mcp
  node/      节点程序 an-node
  server/    AgentNexus 主程序、HTTP 接口（含 MOM、World Adapter、AI 桌面、内省、准入接口；
             World Adapter 分 mom_world_mock.rs / mom_world_des.rs / mom_world_prod.rs 三个适配器）；
             独立 MOM 模拟服务 an-mom；评测工具 an-eval；模拟 agent an-mock-acp
web/         网页界面（AI 桌面外壳在 web/src/desktop/）
evals/       路由评测集
tools/       独立工具：websearch（网页搜索）、dlp-egress（外发脱敏）、ci（门禁脚本）
```

依赖方向只能从上往下：`server → runtime → agents → llm → core`；`node → agents`；`observe` 被 server、runtime 和 node 共用。`des` 是独立的仿真内核，被 `des-mcp`、`runtime`（MOM）和 `server` 使用。`server` 只在测试中依赖 `node` 和 `agents`。

### 4.4 程序

| 程序 | 运行在 | 作用 |
|---|---|---|
| `agentnexus` | 你的主电脑 | 主程序：界面、对话、调度、执行；在本机监听时同时提供 MOM、运营频道、World Adapter 接口 |
| `an-node` | 任何想贡献 agent 的电脑 | 节点 |
| `an-mom` | 开发者 / 演示 | 独立的 MOM 模拟服务（默认 `127.0.0.1:8790`、`data/mom.db`），只做模拟 |
| `an-des-mcp` | 由 MOM 以子进程启动 | 模拟工厂，通过 MCP（stdio）提供 DES 仿真 |
| `an-eval` | 开发者 | 批量测试小模型的路由准确率 |
| `an-mock-acp` | 测试 / 新手体验 | 模拟的 ACP agent，不需要安装任何东西 |

---

## 5. 一个请求的完整旅程

```mermaid
sequenceDiagram
    actor U as 用户
    participant C as Conversation
    participant R as Router + Policy
    participant O as Orchestrator
    participant G as 执行组
    participant A as agent
    participant V as Reviewer

    U->>C: 发消息
    C->>C: 第一步：模型只判断动作（直接回答 / 追问 / 派活 / 跟进），输出很短
    alt 直接回答
        C->>C: 第二步：单独生成回答
        C-->>U: 边生成边显示（流式）
    else 追问
        C-->>U: 立即回复问题
    else 派活
        C->>R: 任务目标
        R->>R: 模型判断类别 → 规则检查
        alt 规则不通过（例如没有可用的 agent）
            R-->>C: 原因（带错误码）
            C-->>U: "暂时无法派发：……"
        else 通过
            R->>O: 创建任务
            C-->>U: "明白，我来根据您的要求做……"
            O->>G: 要一个 agent
            Note over G: 有空闲的立即给；都在忙就排队
            G-->>O: agent
            O->>A: 执行（进度实时推送到界面）
            A-->>O: 结果 + 证据
            O->>G: 归还名额
            opt 需要质检
                O->>V: 审查
                V-->>O: 通过 / 不通过（附问题）/ 需要人工
                Note over O,A: 不通过且还有返工次数：带着问题清单让 agent 再做一轮
            end
            O-->>U: 把结果整理成回复，推送到对话
        end
    end
```

几个要点：

- **判断和回答分两步。** 第一步只输出动作（几十个字），所以很快；确定要直接回答后，第二步再生成回答，并且边生成边显示。以前两者在一次调用里完成，模型要把整段回答写完才能判断结束，用户要等几十秒。
- **对话请求只等决策，不等执行。** 派活后立刻回复"已开始处理"，结果做完后再推送过来。
- **任务执行中用户又发消息**：前台会判断这是对某个进行中任务的"补充要求"还是"取消"。补充要求的做法是：取消旧任务，把要求合并后重新派发。
- **名额在质检前归还**，让排队的任务尽早开始。
- **需要审批的任务**（风险达到 `approval_risk`）创建后停在"待人工"，在任务面板点"批准执行"后才开始。

---

## 6. 任务状态

```mermaid
stateDiagram-v2
    [*] --> CREATED
    CREATED --> QUEUED: 规则允许直接执行
    CREATED --> NEEDS_HUMAN: 风险高，需要审批
    NEEDS_HUMAN --> QUEUED: 人工批准（无 result）/ 人工验收退回返工（有 result）
    NEEDS_HUMAN --> COMPLETED: 人工验收通过（有 result）
    NEEDS_HUMAN --> FAILED: 人工验收退回且返工次数用完（有 result）
    QUEUED --> RUNNING: 分到 agent（忙时在这里排队）
    RUNNING --> FAILED: 执行出错 / 超时
    RUNNING --> COMPLETED: 不需要质检
    RUNNING --> VERIFYING: 需要质检
    VERIFYING --> COMPLETED: 通过
    VERIFYING --> NEEDS_HUMAN: 需要人工判断 / 审查本身出错
    VERIFYING --> QUEUED: 不通过，还有返工次数（重新排队等 agent）
    VERIFYING --> FAILED: 不通过，返工次数用完
    CREATED --> CANCELLED
    QUEUED --> CANCELLED
    RUNNING --> CANCELLED
    VERIFYING --> CANCELLED
    NEEDS_HUMAN --> CANCELLED
```

| 状态 | 含义 |
|---|---|
| CREATED | 刚创建 |
| QUEUED | 等待执行；执行组都在忙时停在这里排队 |
| RUNNING | 已分到 agent、正在执行（返工先回到 QUEUED，分到 agent 后再到这里） |
| VERIFYING | 质检中 |
| NEEDS_HUMAN | 等人工。等待原因按 `result` 区分（契约 T1）：无 result → 待批准（`POST .../approve`）；有 result → 待验收（`POST .../review-verdict`） |
| COMPLETED | 完成（通过质检，或不需要质检，或经人工验收） |
| FAILED | 失败。原因会带错误码，例如 `[E_ACP_HANDSHAKE] …` |
| CANCELLED | 已取消 |

COMPLETED、FAILED、CANCELLED 是终点，进入后不会再变。

**状态守卫**：每次状态变化都写明"允许从哪些状态来"，由数据库的一条带条件 UPDATE 完成（`Store::transition_task` / `finish_task` / `approve_task` / `accept_human_review` 等）。所以：
- 取消和完成同时发生时，谁先写进数据库谁算数：已完成的任务取消不了，交付照常；已取消的任务不再写结果、不再交付；
- 同一个任务被同时批准多次，只有一次生效，只执行一遍；
- 写库和推送状态事件在同一把锁里完成，前端收到的状态顺序与数据库一致。
被拒绝的状态变化记一条 `task.status_conflict`（WARN）。

**超时**（`task_timeout_secs`）：从第一次分到 agent 开始计时，排队等 agent 的时间不算；返工时的排队计入。

服务重启时（WP7 方案 C）：还没起跑的单任务（CREATED / QUEUED，非模板家族）重新排队执行（事件 `task.resume_queued`，`orchestrator.rs` 的 `resume_queued_on_restart`）；可能已有副作用的 RUNNING / VERIFYING 任务标记为 FAILED（`store::recover_interrupted_tasks`）；模板家族不重驱。运行中任务的断点续跑仍不做。

---

## 7. 执行者：agent 与执行组

### 7.1 agent 的种类

| 种类（kind） | 例子 | 运行在 | 说明 |
|---|---|---|---|
| `builtin` | General、Reviewer | AgentNexus 内部 | General 用本地模型 + 5 个工具（时间、计算器、列文件、读文件、写文件），文件只能在工作目录内读写 |
| `cli` | Codex | 本机 | 以命令行方式调用 `codex exec`，参数可配置 |
| `acp` | opencode、Hermes、pi-acp | 本机 | 通过 ACP（Agent Client Protocol）标准协议接入，一个适配器接所有 |
| `node` | `hermes@office-pc` | 另一台电脑 | 通过节点执行，见第 8 节 |

每个 agent 都有一张**能力卡片**：

| 字段 | 含义 | 例子 |
|---|---|---|
| `id` | 唯一名称，执行组配置用它 | `opencode`、`hermes@office-pc` |
| `kind` | 种类 | `acp` |
| `agent_type` | 类型，只有同类型才能进同一个执行组 | `hermes` |
| `role` | 能做哪类事 | `coding` |
| `location` | 在哪台电脑 | `本机`、`Office-PC` |
| `max_concurrent` | 同时最多做几件事 | `1` |
| `enabled` / `disabled_reason` | 现在能不能用；不能用的原因 | `找不到命令 opencode` |

### 7.2 本机 agent 的自动发现

启动时按预设查找命令，找到就注册，不需要任何配置：

| 预设 | 命令 | 角色 |
|---|---|---|
| `opencode` | `opencode acp` | coding |
| `hermes` | `hermes acp` | general |
| `pi` | `pi-acp`（第三方适配器，较不成熟） | coding |
| `claude` | `claude-agent-acp`（npm `@agentclientprotocol/claude-agent-acp`） | coding |
| `codex-acp` | `codex-acp`（npm `@agentclientprotocol/codex-acp`；id 避开内置 Codex CLI 的 `codex`） | coding |
| `cursor` | `cursor-agent acp`（Cursor CLI 原生；不认通用名 `agent`，避免误认） | coding |
| `zcode` | `zcode-acp-server`（社区桥接，需要 Node ≥ 22） | coding |

新预设追加在末尾。每个角色默认用第一个可用的 agent（内置 → Codex → ACP），所以已有用户的默认选择不变；但没有装 Codex 和 opencode、只装了新预设的用户，coding 默认会落到排在最前的那个新预设上。

查找范围：PATH，以及 `~/.npm-global/bin`、`~/.local/bin`、`~/.opencode/bin`、`~/.bun/bin`、`~/.cargo/bin`、`~/.hermes/bin`、`/opt/homebrew/bin`、`/usr/local/bin`。只检查文件是否存在，**不会运行它**。

接入其他 ACP agent 只需三行配置（`id`、`command`、`role`），见第 12 节。

### 7.3 执行组

**执行组 = 某类工作由哪几个 agent 来做。**

```toml
[agents.assign]
coding = "opencode"                                   # 只用一个
general = ["hermes@office-pc", "hermes@mac-mini"]     # 一个主力 + 一个备份
```

规则：

| # | 规则 | 为什么 |
|---|---|---|
| 1 | 成员必须在配置里**明确写出**；系统不会自己找 | 谁在干活应该是确定的、可预期的 |
| 2 | 成员必须**同一类型**（`agent_type` 相同）、**同一角色**，否则报 `E_POOL_CONFIG` | 不同类型的 agent 能力、模型、权限都可能不同，混在一起结果不可预期 |
| 3 | 分配时按顺序找**第一个有空闲名额**的成员 | 主力优先，忙不过来时备份分担 |
| 4 | 全都忙时**排队等待**，有人做完立即接上（事件里显示"排队等待"，日志 `W_POOL_WAIT`） | 处理并发，而不是报错 |
| 5 | **离线**或**未安装**的成员直接跳过 | 备份本来就是为了应对"主力不在" |
| 6 | 执行**出错就报错**，不会换给备份重做 | 见原则 3 |
| 7 | 全部成员都不可用时报 `E_ROUTE_NO_AGENT`，并列出每个成员的原因 | 让用户知道该修什么 |

没有配置执行组的角色：使用该角色**第一个可用**的 agent，顺序是：内置 → Codex → 本机 ACP（自定义的在前，自动发现的在后）→ 节点。

```mermaid
flowchart LR
    T["新任务（coding）"] --> Q{"组里有空闲的？"}
    Q -- "主力有空" --> A1["hermes@office-pc"]
    Q -- "主力忙，备份有空" --> A2["hermes@mac-mini"]
    Q -- "都在忙" --> W["排队，有人做完就接上"]
    Q -- "都离线 / 未安装" --> E["报错 E_ROUTE_NO_AGENT"]
    A1 & A2 -- "执行出错" --> F["任务失败，报告错误码<br/>（不换人重做）"]
```

**Router 总是在全部三类工作中选择。** 早期版本只让模型在"当前有人能做"的类别里选，结果是 coding 没人时，模型会把写代码的请求悄悄改派给 general。现在改为：模型只按任务本身判断类别，没有可用 agent 时由 Policy 明确报错。

### 7.4 ACP agent 的执行过程

ACP（Agent Client Protocol）是编辑器和 AI agent 之间的开放协议。AgentNexus 扮演"编辑器"的角色，把 agent 作为子进程启动，通过标准输入输出通信。

```mermaid
sequenceDiagram
    participant O as AgentNexus（或节点）
    participant X as agent 子进程
    O->>X: 启动，握手（initialize）
    O->>X: 新建会话（工作目录）
    O->>X: 发送任务
    loop 执行中
        X-->>O: 进度：回复片段 / 工具调用 / 计划 / 文件改动
        X->>O: 请求权限（例如"要写文件"）
        O-->>X: 按权限模式自动回答（每次都记录）
    end
    X-->>O: 结束原因
    O->>O: 收集 git diff 作为改动证据
```

| 权限模式 `permission` | 行为 |
|---|---|
| `allow_all`（默认） | 全部允许。任务已经过了规则检查和人工审批，所以默认放行；每次都记录在证据里 |
| `read_only` | 只允许读取、搜索类操作 |
| `deny_all` | 全部拒绝 |

结果中的证据：执行者（`executed_by`）、结束原因、工具调用清单、每次权限请求的处理、git 改动统计。产物优先用 `git diff`；工作目录不是 git 仓库时，用 agent 自己报告的改动。

取消任务时，SDK 会结束 agent 的**整个进程组**（包括它启动的子进程），测试验证过没有残留。

实现使用 ACP 官方 Rust SDK `agent-client-protocol` 5.x。

### 7.5 Codex CLI

以命令行方式调用 `codex exec`，参数模板中的 `{prompt}`、`{workdir}`、`{last_message_file}` 会被替换。不同版本参数可能不同，请先运行 `codex exec --help` 核对。执行后收集 `git diff` 作为证据。

子进程放在独立的进程组里（`crates/agents/src/proc_group.rs`），它启动的 shell、npm、测试等孙进程会一起被清理：

| 场景 | 处理 |
|---|---|
| 正常退出 | 最多再读 0.5 秒剩余输出（孙进程可能还占着输出管道），然后 SIGKILL 组内残留进程 |
| 超时（`timeout_secs`） | 整个组先 SIGTERM，等 3 秒，再 SIGKILL |
| 取消 | 立即 SIGKILL 整个组 |

`web_search` / `web_fetch` 调用的搜索命令用同样的方式管理。每次清理记一条 `agent.process_group_killed`。

Git 证据采集：快照及兜底均复制到独立临时索引，遵守忽略规则、保留真实暂存区。兜底保留相对于现有索引的 diff 语义，可能包含任务开始前已有改动，不代表 HEAD 的完整差异。失败返回“Git 证据不可用”。每条 Git 命令最多30秒，超时/取消复用进程组清理；清理任务持有临时目录直到进程退出，不写回真实索引。Windows 仍仅保证直接子进程清理。

### 7.6 质检与返工

| 任务 | 是否质检 |
|---|---|
| coding | 一律质检 |
| general 且需要生成文档（L3 / L4） | 质检 |
| reviewer 自己的任务 | 不质检 |

审查结论：通过 → 完成；需要人工 → 待人工；不通过 → 带着问题清单返工（默认最多 1 轮），返工用完仍不通过 → 失败。审查本身出错时**不算通过**，进入"待人工"。

### 7.7 用户发起的审查请求（可配置）

上面的质检是系统**自动**做的。用户**主动**说"帮我审查这段 SQL""评估一下这个方案"时怎么处理，由 `[conversation] review_requests` 决定：

| 模式 | 对话里直接给出的短内容 | 对话里的长内容（约 30 行 / 1500 字以上） | 文件中的内容 | 代码仓库中的代码 |
|---|---|---|---|---|
| `reviewer`（默认） | 交给独立审查 | 交给独立审查 | general 读取后审查 | coding 审查 |
| `direct` | 前台直接回答 | 前台直接回答 | general 读取后审查 | coding 审查 |
| `auto` | 前台直接回答 | 交给独立审查 | general 读取后审查 | coding 审查 |

取舍：`reviewer` 有记录、有证据、由独立的一方完成，但每个简单请求都多一轮后台任务；`direct` 最快，但前台"自己审自己"；`auto` 折中。三种模式都可以用评测集对比（第 9.4 节）。

无论哪种模式，需要读取文件或仓库才能审查的请求都交给能读取它们的角色（Reviewer 本身不能读文件）。

### 7.8 多 Agent 分工与协作

四个 Agent 角色（C-Agent 会话前台、Decision Harness 意图与路由、O-Agent 编排、S-Agent 结果整合）对应哪些部件见 [0.2 节](#02-分层架构)“角色与部件对照”；本节固定它们之间的交接数据、失败回退和结果整合规则。各线职责以[研发线表](INTEGRATION_PLAN.md)为准，本节不复述。

| 项目 | 内容 |
|---|---|
| 状态 | **有效**（2026-12-03 用户批准，按分期实施：P1 已落地 #539；P2 身份见 [13.2 节](#132-服务端身份与权限的实施分期)）；缺口与分期见 [PLAN.md](PLAN.md)「多 Agent 分工：缺口与分期」 |
| 来源 | 派工 [Issue #397](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/397)（[职责补全决定](decisions/2026-11-26-workstream-realignment.md)）；原为独立文件 `docs/multi-agent-roles.md`，2026-12-05 并入本节（[决定 2026-12-05-merge-top-level-designs](decisions/2026-12-05-merge-top-level-designs.md)） |
| 负责线 | 第 4 线（调度使用、路由效果、结果整合）；Agent/连接器接入与资料注入归第 5 线 |
| 相关 | [ai-desktop/DESIGN.md](ai-desktop/DESIGN.md) 第 6 节（异步执行、证据与受控动作） |

#### 7.8.1 交接数据契约（现状已实现，固定为协作契约）

跨角色传递的数据结构**已经存在并被测试覆盖**；本节把它们钉为角色间契约——任何一侧改动都要过对端评审（第 4/5 线交叉文件见五线表接口约定）。

##### 7.8.1.1 外壳 → C-Agent
- 用户消息：`Message { role, content }`（会话历史持久化于 `messages` 表）。
- 当前作用域与入口信号：桌面端经 `x-desktop-principal` 夹具头（无头回退 `local`，5.2a 契约）；由第 1 线提供（场合信号接口约定）。

##### 7.8.1.2 C-Agent → Decision Harness
- 回合判断输入：历史窗口 + 判断清单摘要（第 5 线 S4/S5 注入，**只进路由请求、不进任务上下文**——ROUTE_DIGEST_HEADER 线索段与 route_ctx 剥离，#360/#435）。
- 输出：`TurnDecision`（Respond / Delegate / Clarify / ManageAgents / FollowUp）——结构化 JSON，模型输出格式错误按 `LLM_FORMAT` 重试后报错（AG.2：无可用执行者不换派，前台大白话说明）。

##### 7.8.1.3 Decision Harness → O-Agent
- 路由决策：`RouteDecision { task_class, execution_role, required_tools, risk_level, reason, template_id, deliverable, slots_ok }`。
- Policy 裁决：`PolicyVerdict { auto_execute, needs_review, notes, candidates }`（确定性规则，不调模型）。
- 提交：`Orchestrator::submit(conversation_id, goal, context, route, policy, exec_material)`——`context` 只装路由纯净摘录；会话资料/个人记忆走独立的 `exec_material`（tasks.exec_material 列，#360），执行时仅本机执行者注入，外部 A2A 不下发。

##### 7.8.1.4 O-Agent → 执行者（内置 / ACP / A2A / 节点）
- 任务规格：`TaskSpec { task_id, conversation_id, goal, context, route }`（an-core 公开类型；TS 绑定随之再生）。
- 租约：`registry.acquire_for(role, risk)` → `Assignment`（agent_id/kind/location/member_index/round），先记执行者再转 RUNNING。
- 外发边界：本机工具与 LLM 走 EgressGuard（enforce 拒发 / audit 记录）；外部 A2A 出站 goal/context 分字段过守卫（#360 防线二），资料块不下发并记 `task.exec_material_withheld`。

##### 7.8.1.5 执行者 → O-Agent → S-Agent → C-Agent
- 结果：`TaskResult { status, summary, artifacts, evidence, errors }`；外部 agent 结果标注「未经核实」（RT-ADM-15）。
- 质检：`ReviewVerdict`（返工轮次上下文追加审查问题，`set_task_context`）。
- 事件：DESIGN 第 10 节事件族（`task.*`、`agent.run_start/run_end`、`conversation.*`、`store.*`），全部关联 task_id/conv_id。
- 交付：Composer 组装交付消息（LLM 不可达退回模板）；回复落 `messages` 表 + 任务卡片（AG.4）。

#### 7.8.2 失败与回退矩阵（现有语义，固定为契约）

| 失败点 | 现行为 | 契约依据 |
|---|---|---|
| 回合判断格式错误 | `LLM_FORMAT` 重试后前台致歉，不换派 | AG.2、prompts.rs |
| 路由无可执行 agent | `ROUTE_NO_AGENT` → 前台大白话说明 + 替代办法；管理类意图给引导话术（两道安全网） | AG.2、conversation.rs |
| 执行者获取失败 | `task.no_agent` 事件，任务带错误码失败 | orchestrator |
| 执行超时 | deadline 到点 `TASK_TIMEOUT` 失败；取消经进程组 SIGTERM→SIGKILL | proc_group、orchestrator |
| 同会话并发 | ConvLock 串行（先到先得），无竞争走 try_lock 快路径（`waited` 布尔判据，#359） | conv_lock.rs |
| 模板并行分支 | 子任务独立跑；汇合 `insert_join_if_absent` 原子去重（#301；exec_material 插列后参数位 ?14，#407 回归教训） | template_orch |
| 质检返工 | `ReviewVerdict` 触发重试轮，审查问题追加进 context；名额在审查前归还 | orchestrator run_with_review |
| 高风险/参数不足 | Policy 判 `needs_human` → NeedsHuman 待审批；批准按 A1～A3（绑定操作者/参数版本/有效期，幂等一次） | identity-and-approval 契约 |
| 外发守卫拒绝 | 工具/LLM/A2A：enforce 拒发（`E_EGRESS_BLOCKED/REVIEW/UNAVAILABLE`），audit 记录放行 | egress.rs、#360 |
| 外部 agent 失败 | 结果映射 Failed + 错误透传；HTTP 错误/坏 JSON/超时分别带错误码 | a2a.rs（RT-ADM-15） |
| 进程重启 | 任务状态与上下文在 tasks 表（服务重启后可批准续跑）；**进程内断点续跑依赖持久队列，未承诺**（ai-desktop DESIGN §6 声明） | orchestrator、ai-desktop §6 |

#### 7.8.3 结果整合规则（S-Agent 权威规则）

首版已实现：结果 = `TaskRecord.result`（summary/artifacts/evidence）+ 核验标注 + 任务事件呈现；Composer 出交付消息。在此之上固定四条规则：

1. **来源标注**：外部 agent（A2A/节点）的产出一律带「未经核实」证据标注；内置执行者带工具与命令证据（已有）。
2. **事实/推断/待核实分层**：报告类产物区分三段（对齐 ai-desktop §6 产物面板）；资料块与内省发现带「待核实」状态的，回答若省略风险提示由程序补齐（CH-G2c，#402）——S-Agent 呈现层不得剥掉该提示。
3. **单任务权威**：一个任务的历史 Run 保持可查，迟到事件不覆盖当前主 Run 状态（ai-desktop §6 已定）；S-Agent 不做跨 Run 合并，只呈现当前权威 Run。
4. **多任务聚合（缺口 → P1）**：跨任务汇总（如一周报告聚合多个 Run 的产物）首版未实现；以「聚合只读投影 + 逐条来源链接」实现（见 [PLAN.md](PLAN.md)「多 Agent 分工：缺口与分期」P1），不做产物改写。

#### 7.8.4 与横切的边界（只列接口，职责见研发线表）

- **准入（5 线）→ 调度（4 线）**：准入记录（AdmissionRecord/激活）是 registry 注册的唯一来源；调度侧只按 kind/role/risk 选用。
- **资料（5 线）→ 路由效果（4 线）**：S4/S5 注入物以「判断线索 + 资料块」两路交付；路由效果以路由评测集共同验收（workstream-realignment 接口约定）。
- **主动消息候选（4/5 线）→ 出口（1 线）**：任务事件（完成/失败/待处理）以候选交第 1 线提醒管道，不直接推用户。
- **身份（4 线实现）→ 各消费方**：A7 过滤在服务端各读模型与执行入口落地；夹具身份（alice/bob/supervisor）标明「测试身份」（B4），迁移方案见 [13.2 节](#132-服务端身份与权限的实施分期)。

#### 7.8.5 变更记录

| 日期 | 变化 | 关联 |
|---|---|---|
| 2026-11-27 | 方案稿新建（#397 首交付物，待批准） | #397、workstream-realignment |
| 2026-12-05 | 并入 DESIGN 第 0.2 节（角色对照）与本节；缺口与分期移入 PLAN | 决定 2026-12-05-merge-top-level-designs |

---

## 8. 节点：用其他电脑上的 agent

### 8.1 为什么需要节点

ACP 是通过"启动子进程"来通信的，只能用**同一台电脑**上的 agent。用户的 agent 可能装在另一台电脑上，所以需要在那台电脑上运行一个小程序——**节点**（`an-node`）。

为什么不让 AgentNexus 直接远程连 agent，而要在中间加一个节点？

| 好处 | 说明 |
|---|---|
| 本机的事在本机做 | 自动发现 agent、工作目录、git 改动收集，都在 agent 所在的电脑上完成，路径和证据都是对的 |
| 安全边界在那台电脑上 | 权限规则、允许的工作目录由节点在本机执行 |
| 通用 | 节点上跑的是 opencode、Hermes 还是以后的新 agent，AgentNexus 这边都一样 |
| 不依赖 macOS | 自动发现用 mDNS 标准协议（纯 Rust 实现），macOS、Linux、Windows 都可以 |

### 8.2 工作方式

```mermaid
sequenceDiagram
    participant N as an-node（另一台电脑）
    participant AN as AgentNexus
    participant U as 用户

    N->>N: 启动：发现本机 agent，生成 6 位配对码
    N-->>AN: 局域网广播（mDNS）
    AN->>AN: 「节点」页显示：发现 Office-PC
    U->>AN: 输入配对码
    AN->>N: 读取身份（无需认证），检查协议版本
    AN->>N: 用配对码换令牌
    N-->>AN: 长期令牌（配对码立即作废，换新的）
    AN->>N: 读取 agent 列表
    AN->>AN: 注册为 hermes@office-pc 等
    loop 每 15 秒
        AN->>N: 心跳（读取 agent 列表）
        Note over AN: 失败：标记离线，执行组跳过它<br/>恢复：自动重新可用
    end
    AN->>N: 执行任务
    N-->>AN: 进度（实时）… 结果
    Note over AN,N: 取消任务 = 断开连接，节点立即结束 agent 进程
```

### 8.3 配对与安全

| 规则 | 说明 |
|---|---|
| 配对码 | 6 位数字，10 分钟有效，**用一次就作废**，节点会显示新的 |
| 输错保护 | 同一个配对码输错 5 次，节点自动换新码（防止暴力尝试） |
| 令牌 | 配对成功后发放的长期令牌，之后所有请求都要带上；保存在节点的 `~/.agentnexus-node/node.json`（只有当前用户可读）和 AgentNexus 的数据库 |
| 未配对的请求 | 一律拒绝（`E_NODE_AUTH`），只有"读取身份"接口不需要认证 |
| 并发保护 | 节点自己也会检查每个 agent 的并发上限，超出时拒绝（`E_NODE_BUSY`） |
| 解除配对 | 在「节点」页点"解除配对"，AgentNexus 删除令牌，该节点的 agent 立即不可用 |

⚠️ **局域网通信目前是明文 HTTP**：任务内容、代码改动在局域网内可能被他人看到。只在可信的网络（家里、公司内网）使用；跨网络请用 Tailscale 等私有网络，不要把节点暴露到互联网。见第 13 节。

### 8.4 节点上线与离线

- AgentNexus 启动时先从数据库读出已配对的节点，标记为离线；随后的心跳把它们更新为真实状态。
- 节点离线时，它的 agent 显示为不可用（原因"节点 X 离线"），执行组会跳过它们；正在执行的任务会因连接中断而失败（`E_NODE_UNREACHABLE`）。
- 节点恢复后，下一次心跳自动恢复可用，排队中的任务会被唤醒。
- 节点拒绝令牌（例如节点的数据被清掉了）时报 `E_NODE_AUTH`，需要重新配对。

### 8.5 节点的配置

全部可选，不写配置也能直接运行。命令行参数会覆盖配置文件：

```bash
an-node                                   # 全部默认
an-node node.toml                         # 使用配置文件
an-node --port 7799 --name 办公室电脑 --workdir ~/code/demo --no-advertise
```

| 配置项 | 默认值 | 说明 |
|---|---|---|
| `name` | 本机名 | 显示名称；会成为 agent id 的后缀（`hermes@办公室电脑`） |
| `bind` | `0.0.0.0` | 局域网使用需要它；只给本机用改成 `127.0.0.1` |
| `port` | `7788` | |
| `workdir` | `~/agentnexus-node/workspace` | agent 的默认工作目录，建议是 git 仓库 |
| `state_dir` | `~/.agentnexus-node` | 节点身份和令牌 |
| `advertise` | `true` | 是否在局域网广播 |
| `log_dir` | `~/.agentnexus-node/logs` | JSON 日志目录 |
| `[acp] auto_detect` | `true` | 自动发现本机 agent |
| `[[acp.agents]]` | 无 | 自定义 agent，写法与 AgentNexus 相同 |

### 8.6 节点接口

| 接口 | 认证 | 作用 |
|---|---|---|
| `GET /node/info` | 无 | 节点身份：id、名称、版本、协议版本、操作系统 |
| `POST /node/pair` | 配对码 | 换取令牌 |
| `GET /node/agents` | 令牌 | agent 列表（也用作心跳） |
| `POST /node/run` | 令牌 | 执行任务；响应是实时事件流：若干 `progress`，最后一个 `result` 或 `error` |
| `GET /node/diagnostics` | 令牌 | 节点的诊断信息 |

局域网广播的服务类型是 `_agentnexus._tcp.local.`，附带 `id`、`name`、`ver`、`proto`、`os` 信息。

---

## 9. 模型调用：让小模型稳定输出

### 9.1 结构化输出

所有需要模型做决定的地方（Conversation 判断、Router 分类、General 每一步、Reviewer 审查），都要求模型输出**固定格式的 JSON**。

```mermaid
flowchart LR
    A[发请求<br/>附带 JSON Schema] --> B[去掉 &lt;think&gt; 思考段落]
    B --> C[找出第一个完整 JSON]
    C --> D[按格式解析]
    D --> E[业务检查<br/>例如工具名必须存在]
    E -- 通过 --> OK[返回]
    E -- 不通过 --> R{还能重试?}
    C -- 没找到 --> R
    D -- 格式错 --> R
    R -- 能 --> FB["把模型的原输出和错误原因<br/>一起发回去，让它改"] --> A
    R -- 不能 --> ERR["失败 E_LLM_FORMAT<br/>保留每次的原始输出"]
```

| 做法 | 说明 |
|---|---|
| 三种格式约束方式 | `json_schema`（默认，较新的 llama.cpp 会据此限制输出）、`json_object`（llama.cpp 旧写法）、`prompt_only`（只靠提示词，兼容性最好） |
| 扁平的格式 | 所有字段都必填，不适用的填空字符串；比嵌套、可选字段更适合小模型 |
| 用枚举限制选项 | 角色、工具名都写成固定选项，模型无法编造不存在的 agent 或工具 |
| 出错反馈 | 把具体错误（"action=delegate 时 task_goal 不能为空"）发回给模型重试，默认最多重试 2 次 |
| 按角色选模型 | `[models]` 可以给 Conversation、Router、General、Reviewer 分别指定模型 |

### 9.2 前台的判断规则（提示词）

前台（Turn Controller）的提示词集中在 `crates/runtime/src/prompts.rs`。根据第一次本地评测（27B 模型，26 条）的错判分析，规则改成**按优先级排列、命中第一条即停止**：

| 优先级 | 动作 | 什么时候 |
|---|---|---|
| 1 | follow_up | 用户在补充、修改、取消某个进行中的任务 |
| 2 | delegate（必须） | 精确计算；当前日期时间；读写工作目录文件或生成并保存文档；改代码仓库；审查请求（视审查模式）——**即使模型自己会也不能直接回答** |
| 3 | clarify | 缺少无法自行确定的关键信息。路径、格式、测试命令等执行者能确定的细节不算 |
| 4 | respond | 其余：闲聊、常识、建议、在对话里给示例代码 |

另外两点：
- **把工具清单告诉前台**。以前只有 Router 能看到，前台不知道"现在几点"可以交给 `current_time`，只好反问时区；
- **说明系统有默认工作目录和代码仓库**，用户提到"项目""仓库""某个文件"时不必追问路径。

直接回答的提示词也在这个文件里：要求先给结论，不编造需要工具才能获得的信息（时间、文件内容、精确计算结果）。

### 9.3 流式回答与模型分工

- 回答通过推理服务的流式接口（`stream: true`）逐段生成，每段立即推送到界面（`assistant_delta` 事件，只推送不写数据库）；生成完后作为正常消息保存，消息 id 与片段的 `stream_id` 相同，界面无缝替换。
- 推理模型的 `<think>…</think>` 思考段在流式过程中就被过滤，包括标签被拆在两段之间的情况。
- 推理服务不支持流式时，自动退回一次性生成（日志 `conversation.reply_stream_failed`）。
- `[models]` 可以给"判断"（`conversation`）和"回答"（`reply`）分别指定模型：判断用小而快的模型，回答用质量更好的模型。

### 9.4 路由评测

`an-eval` 只跑"判断 + 路由"，不执行任务，用于对比不同模型、不同提示词。

| 评测集 | 条数 | 用途 |
|---|---|---|
| `evals/routing-v1.jsonl` | 26 | 第一次评测用的集合，保留用于和 27B 基线对比 |
| `evals/agents.jsonl` | 90 | AG.4 对话里管理助手（正例 54、反例 36），由 `evals/make_agents_dataset.py` 生成；用 `an-eval ... --agent-management` 跑；动作、agent_op、agent_id 都对才算对，门槛 96% |
| `evals/routing.jsonl`（v2） | 90 | 主评测集，由 `evals/make_dataset.py` 生成 |

v2 覆盖：闲聊常识建议（18）、追问（9）、计算与时间（9）、文件与文档（12）、改代码（12）、高风险（4）、审查请求（12，期望随审查模式变化）、跟进进行中的任务（8）、多轮对话（6）。样本可以带对话历史、进行中的任务，以及不同审查模式下的不同期望。

工具输出：整体通过率；动作、角色、类别、工具、风险、跟进任务的准确率；动作混淆矩阵；误判分类（多派、漏派、多问、少问、漏跟进、错跟进……）；按标签的通过率；判断和路由各自的延迟。每次运行生成逐条结果（含模型原始输出）和一份汇总 JSON。两次结果（两个提交，或同一次提交的两套配置）用 `evals/compare.sh` 对比，报告写明数据集版本、两侧提交、模型、提示词版本、逐条差异、准确率、新增错误和已修复。用法见 `evals/COMPARE.md`。提示词还没有单独的版本号，报告里写成 `prompts.rs@<该侧提交>`。

完整的评测步骤、报告模板和建议达标线见 `evals/EVAL_PROMPT.md`，可以直接交给本地 Claude 执行。

### 9.5 General Agent 的工具调用

General Agent 没有用推理服务自带的"函数调用"功能（不同小模型对它的支持差别很大），而是每一步都让模型输出 `{"action": "tool_call" | "final", "tool", "args", "answer"}`。

当路由同时要求 `web_search` 与 `write_file`（研究报告）时，不走上述逐步循环，改由代码控制固定流程（实现见 `crates/agents/src/report.rs`）：

1. **规划**：模型输出结构化大纲（标题、路径、各章 id/标题/范围/检索词）；章数 1–5，每章 1–2 个查询。
2. **检索**：代码按大纲并行调用 `web_search`，查询去重，全文最多 `report_max_searches` 次；结果编号为 `[S1]`…；全部失败则任务失败，不凭记忆写。
3. **写章**：每章一次模型调用，直接输出 Markdown；同时最多 `report_parallel` 路；失败重试 1 次后标为 missing。
4. **汇合**：代码按大纲顺序拼装成功章节，把 `[Sn]` 换成检索到的真实链接并剔除未知编号，生成参考资料列表；模型再写一次摘要与结论；过半章节成功才算完成，缺失章节写在交付说明里，不用其他章填补。

章节结果的信封字段与 9.6（`branch_id` / `status` / `missing` / `payload`）对齐，并行发生在 General 内部；编排器模板拆分仍按 9.6，研究报告暂不接入。取消任务时中止进行中的模型请求与检索子进程（`proc_group`）。

### 9.6 M4：模板拆分与输入输出 JSON

本节是 M4.3 的设计。**校验（RT-TPL-01～10）与编排接入（RT-TPL-11～16 / E2E-TPL）已实现**（`template.rs`、`builtin_templates.rs`、`orchestrator`/`store` 父子任务）。方按见 [fencing/WP4_IMPLEMENTATION_PLAN.md](fencing/WP4_IMPLEMENTATION_PLAN.md)。未命中模板时仍是一条消息一个动作；不做模型现场编图。**模板从哪里来（发布快照 / 匹配卡 / 缺口回流）见 [template-sourcing.md](template-sourcing.md)（#578，方案稿待批）**。

能串行做完的留在一个 agent 里。只有几路都长、互不等待、串起来会超过一次任务能扛住的时间，才套模板并行。模型不现场编图。图是人手写的模板；能力卡片只声明节点上谁能做（`id`、角色、输入输出类型、并发、产物），不声明边。

Router 只做封闭选择题，不承担工序知识。输出保持扁平 JSON，字段都必填，不适用的填空字符串：

```json
{
  "template_id": "",
  "deliverable": "",
  "slots_ok": "no"
}
```

| 字段 | 取值 | 程序怎么用 |
|---|---|---|
| `template_id` | 已注册模板的 `id`，或空字符串 | 空字符串表示不拆，走现有的单动作 |
| `deliverable` | 该模板声明的交付物名称，或空字符串 | 必须与模板一致，否则拒绝拆分 |
| `slots_ok` | `yes` 或 `no` | `no`、模板未注册、或卡片对不上，整单退回一个 agent |

吃不准就不拆。拆错会并行跑出几路废结果。

模板本身也是 JSON。程序在加载时检查：无环、每个 `capability` 能在能力卡片里找到、分支数量不超过后台槽位、下游要的字段上游声明了。分支内部的先后写在 `serial_steps` 里，留给这一路的 agent，不拆成图上的节点。

```json
{
  "id": "quote",
  "deliverable": "报价单",
  "required_slots": ["序列号或型号", "交期"],
  "branches": [
    {
      "id": "damage",
      "capability": "general",
      "serial_steps": ["读测量值", "对照修复限度", "给出可修结论和工时"],
      "output_required": ["verdict", "hours"]
    },
    {
      "id": "parts",
      "capability": "general",
      "serial_steps": ["取原厂清单", "对库存和替代件", "算缺件金额"],
      "output_required": ["shortage_amount"]
    },
    {
      "id": "history",
      "capability": "general",
      "serial_steps": ["查本机维修", "查同型号返修", "给保修风险"],
      "output_required": ["warranty_risk"]
    }
  ],
  "join": { "capability": "general", "writes_file": true }
}
```

每一路返回同一个信封。`status` 不是 `ok` 时 `payload` 必须是空对象，汇总不得用别的路填补。

```json
{
  "branch_id": "damage",
  "status": "ok",
  "missing": "",
  "payload": { "verdict": "可修", "hours": "6" }
}
```

| 字段 | 规则 |
|---|---|
| `branch_id` | 必须等于模板里的分支 `id` |
| `status` | `ok`、`missing`、`failed` 三者之一 |
| `missing` | `ok` 时为空；否则写缺的是哪一项 |
| `payload` | `ok` 时必须带齐该分支的 `output_required`，且不得多出未声明的键；其他状态为 `{}` |

汇合的输入是各路信封组成的数组，键必须盖住全部 `branch_id`，缺席的一路记为 `status: "missing"`。`writes_file` 为真时，由汇合任务把文件落盘。Composer 只根据这份汇合结果回复用户：文件名、各路结论、缺了哪一路。它不重新取数，也不编造未出现的字段。

第一批只放三张模板，评测用现场原话，并放上「看起来专业但只有一台、数据已经在消息里」的反例。准确度只考核 `template_id`、`deliverable`、`slots_ok`。判错记在这一层，经现有纠错进入评测草稿；人不确认就不改线上模板。

| 模板 `id` | 何时并行 | 每路内部仍串行 | 交付物 |
|---|---|---|---|
| `quote` | 损伤、物料、历史三路互不等待，客户等当天修复价 | 测量后再对限度；物料号确定后再查替代件；本机故障类别确定后再统计同型号 | 报价单 |
| `stop_line` | 一批机台彼此无关，逐台串行会占满检验档期 | 同一台内：铭牌、检测、出厂参数、超差、处置 | 停线清单 |
| `release` | 试验、合规、客户条款三条线都没完不能发货 | 循环结束后才读曲线；批次号确定后才查材质证明；条款列出后才对现场记录 | 放行单 |

#### 9.6.1 模板来源：发布快照、匹配卡、缺口回流

| 项目 | 内容 |
|---|---|
| 状态 | **有效**（方案随 PR #624 合并获批；T1 注册表版本化已落地；T2 匹配卡、T3 晋升接口待做） |
| 来源 | 派工 [Issue #578](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/578)；[原型对照决定](decisions/2026-12-04-prototype-review-outcomes.md) D-03；[可沉淀 DAG 报告](briefs/dag-relos-datacollection-bridge-report.html) 第 4、5 节；原为独立文件 `docs/template-sourcing.md`，2026-12-05 并入本节 |
| 负责线 | 第 4 线（任务拆分与模板）；配合第 5 线（RelOS 组织知识） |

**一句话**：把 9.6 节「图是人手写的模板」补全为「图的唯一来源是 Data Collection 发布快照的注册模板（内置三张是本期手写种子，同受注册表管辖）；Router 封闭选择后必须经用户匹配卡确认；执行缺口只回流 Data Collection 候选池，永不自动改线上模板」。

##### 9.6.1.1 背景

9.6 节定了模板的**形态与执行**（JSON 模板、封闭选择、加载校验、信封汇合），但没回答**来源**：图从哪里来、谁维护、错了怎么改。原型 P2/P3 隐含的答案是模型现场编图，被 D-03 否决；正确来源是外部项目 Data Collection（采集制造专家真实工作流）发布的流程快照，经 RelOS 组织知识层强化后晋升为可执行模板（DAG 报告三态生命周期：Draft → Constrained → Executable）。

##### 9.6.1.2 定了什么

###### 9.6.1.2.1 发布快照：模板按版本注册，来源唯一

1. **注册表是唯一权威**：运行时只执行注册表里的模板；注册表条目 = `{template_id, version, source, template_json, promoted_at, evidence_ref}`。9.6 的加载校验（无环 / capability 命中 / 分支 ≤ 槽位 / 字段闭合）在注册时执行，注册表内条目不再重复校验。
2. **来源枚举**：`source = builtin | data_collection`。
   - `builtin`：现有内置三张（quote / stop_line / release，`builtin_templates.rs`）——它们是本期手写种子，**不是独立来源体系**，注册后与快照模板同规则管辖；后续新增 builtin 视为人工走 Data Collection 同级的注册流程（PR 评审 + 校验）。
   - `data_collection`：Data Collection 发布的流程快照，**按版本注册、钉版本、不静默覆盖**（同 `template_id` 新版本 = 新条目，旧版本保留供案例追溯）。
3. **版本留痕**：案例卡与任务记录已存的 `template_id` 本期不带版本字段（保持既有接口不变）；注册表按「注册时间最近的可执行版本」解析运行时引用——案例追溯旧版本由注册表按时间对齐（实现卡给出精确口径）。**不改 `AgentAdapter` trait 与既有 HTTP 接口签名**。
4. **运行时不变量（验收红线）**：Router 输出 `template_id` 为空或未注册 → 整单退回单 agent（9.6 既有语义）；**不存在任何代码路径让模型生成或修改流程图结构**。

###### 9.6.1.2.2 匹配卡：封闭选择之后，用户确认之前

1. **流程**：Router 封闭选择（`{template_id, deliverable, slots_ok}`）命中模板 → **不直接拆分执行**，先向用户呈现匹配卡；用户确认后才进入模板拆分。`template_id` 为空或 `slots_ok=no` → 不出卡，退回单 agent（与 9.6 一致）。
2. **卡片内容**：模板名（deliverable）、版本、来源（`data_collection` 快照的发布时间 / `builtin`）、分支数与各路交付物、`required_slots` 缺口提示。只呈现已注册模板的声明内容，**不含模型生成的工序描述**。
3. **确认语义**：用户确认 = 批准一次拆分执行，不是批准模板本身；拒绝 = 本轮退回单 agent（记录拒绝原因候选，供回流参考，见 2.3）。会话级「记住选择」不做（每任务独立确认，避免静默扩权）。
4. **入口与事件**：卡片走桌面任务侧确认卡（C2 动作网关既有模式：绑定 revision、幂等、`decided_by` 落库）；事件名 `template.match_proposed` / `template.match_confirmed` / `template.match_rejected` 登记 [DESIGN.md](DESIGN.md) 第 10.3 节，关联 `task_id`。
5. **夹具期口径**：真实身份落地前（#397 S4 前），匹配卡确认人按夹具身份记录并按 B4 标「测试身份」。

###### 9.6.1.2.3 缺口回流：只进候选池，不自动改线上

1. **触发**：执行中登记的缺口（信封 `missing` 分支、join 缺字段、用户在匹配卡拒绝并给出原因、轨迹中反复出现的失败边）作为**候选**回传 Data Collection。
2. **回流载体**：复用 9.6 信封与任务轨迹，新增只读导出口（实现卡定字段）；**候选永远不直接进入注册表**。
3. **闭环**：Data Collection 修订草稿 → RelOS 审核（置信度 + 人审）→ 走 9.6.1.2.1 的快照注册流程重新晋升——**改模板的唯一路径是再走一次晋升门槛**（DAG 报告：回流不得自动改写线上模板，与 9.6「人不确认就不改」一致）。

###### 9.6.1.2.4 与 RelOS 的接口边界（第 5 线）

| 事项 | 归属 |
|---|---|
| Draft → Constrained 的关系强化、置信度、人审 | 第 5 线（RelOS） |
| 晋升决策的输入（confidence_min、reviewers、active 状态） | 第 5 线产出，注册时作为 `evidence_ref` 存档 |
| Executable 晋升校验与注册 | 第 4 线（本节 9.6.1.2.1；实现卡 `POST /templates/promote` 概念接口见 DAG 报告 5.3，**字段沿用 5.2 晋升契约**：workflow_id+版本 → `id`、交付物 → `deliverable`、并行簇 → `branches[]`、单路步骤 → `serial_steps`、角色需求 → `capability`、产出/证据槽 → `output_required`+信封、RelOS 置信度 → 晋升门槛元数据） |
| 运行日志/missing 回流 RelOS | 第 4 线导出（9.6.1.2.3），第 5 线消费 |

边界原则：RelOS 关系**只用于晋升决策**，不作为运行时执行边源；运行时的边只存在于注册模板的 JSON 里（9.6 既有原则）。

##### 9.6.1.3 分期

| 期 | 内容 | 交付 |
|---|---|---|
| T1 | 注册表版本化（source/version/evidence_ref）+ builtin 三张迁移为注册条目（行为兼容，既有 RT-TPL-11~16 全绿） | RT 用例：版本钉扎、未注册退回、同 id 新版本不覆盖旧案例追溯 |
| T2 | 匹配卡确认闸（Router 命中 → 卡 → 确认 → 拆分）+ 三个事件埋点 | RT 用例：命中出卡、拒绝退回单 agent、确认后拆分；E2E 侧栏确认卡 |
| T3 | 晋升注册接口（概念接口 5.3 落地，含校验链）+ 缺口回流导出 | RT 用例：校验链拒绝 / pending_human / registered 三态 |

依赖说明：T2 的确认卡复用 C2 网关模型（#198 既有），无新增审批模型；T3 的 `POST /templates/promote` 是新增公开接口，**实现卡开工前按 AGENTS.md「修改范围」单列方案**。

##### 9.6.1.4 明确不做

- 模型现场编图 / 运行时生成未注册流程图（D-03 红线）。
- 自动晋升、自动改写线上模板（回流必走晋升门槛）。
- 基础库（D-04：本期不做）；按分数选人、指派给人（D-07）。
- Data Collection 对接代码（实现另开单）。
- 会话级「记住模板选择」。

##### 9.6.1.5 出问题先看

- 模板没被选中：Router 输出 `template_id` 是否为空 → 注册表有无该 id 的**可执行**版本 → 匹配卡是否被拒绝。
- 案例追溯版本对不上：注册表 `promoted_at` 时间对齐口径（T1 实现卡）。
- 事件缺失：DESIGN 10.3 `template.match_*` 是否登记、`task_id` 是否关联。

##### 9.6.1.6 变更记录

| 日期 | 变化 | 关联 |
|---|---|---|
| 2026-12-04 | 方案稿新建（#578，待用户批准） | #578、D-03、DAG 报告第 4/5 节 |
| 2026-12-05 | 方案随 PR #624 合并获批；T1 落地：TemplateRegistry 版本化（RegisteredTemplate{source,version,promoted_at,evidence_ref}；解析视图取最新版、完整历史可追溯；register_versioned 校验来源枚举与模板合法性）；RT-TPLSRC-01~03（Red→Green：Red=现状 new() 同 id 报「模板 id 重复」）。RT-TPL-11~16 与 lib 全绿（行为兼容） | #578、#624 |
| 2026-12-05 | 并入 DESIGN 第 9.6.1 节；状态行改为有效（原文件抬头仍写“方案稿”，与 #624 获批不符） | 决定 2026-12-05-merge-top-level-designs |

### 9.7 指名专业 Agent 直接回答

用户在任意会话里用 `@名字` 指定由哪个专业 Agent 回答。

| 项目 | 内容 |
|---|---|
| 状态 | **有效**（方案随 PR #625 合并获批；M1、M2 已落地；M3 输入框 @ 选择与署名展示由第 1 线配合） |
| 来源 | 派工 [Issue #590](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/590)；[决定 2026-12-04-agentone-single-user](decisions/2026-12-04-agentone-single-user.md) 第 4 条（D-08 / D-08a）；原为独立文件 `docs/agent-mention-routing.md`，2026-12-05 并入本节 |
| 负责线 | 第 4 线（路由与决策）；配合第 1 线（输入框 @ 选择与署名展示） |
| 上位 | [7.8 节](#78-多-agent-分工与协作)（C-Agent / Decision Harness 职责）；本文第 9 节（Router 封闭选择）；[宪章](PRODUCT.md) CH-P2、CH-P3、4.1 |

**一句话**：消息文本里的 `@名字` 是**用户对执行者的指名**，优先级高于 Router 分类选择——被指名的已注册 Agent 直接回答并署名；名字不存在/有歧义时明确报错提示，绝不静默回退；风险闸门与批准链路一律照走，指名不绕过围栏。

#### 9.7.1 背景（方案提出时的现状）

- 消息文本没有任何 @ 识别；`router.rs` 只按任务分类（`route()` 封闭选择）选执行角色，不接受用户指名。
- 「专业 Agent」没有可被指名的对象：现有的是执行角色（`general` / `reviewer` / …）与注册的 Agent 卡片（`registry.cards()`：内置 + ACP/CLI 准入 agent）。
- 代码事实：2026-12-04 master `21c6aae` 上 `grep -rniE "mention|@agent|at_agent" crates web/src` 无相关实现。

#### 9.7.2 定了什么

##### 9.7.2.1 「专业 Agent」最小模型

指名对象 = **注册表里的 Agent 卡片**（与 [7.8 节](#78-多-agent-分工与协作)的部件对应，不新建体系）：

| 字段 | 来源 | 说明 |
|---|---|---|
| `agent_id` | 卡片 id（内置如 `general`；接入如 `hermes@office-pc`） | 指名的规范名 |
| `display_name` | 卡片显示名 | `@` 匹配的别名之一 |
| 署名 | 卡片显示名 | 轨迹与结论署名用（CH-P2） |
| 能答范围 | 卡片能力声明（capabilities/roles） | 仅用于匹配卡/提示展示，**不做指名时的能力校验拒绝**（用户指名优先，答不好是质量问题不是权限问题） |

不做：agent 间互相 @（群聊）、专业 Agent 主动插入当前会话（D-08：主动意见走内省候选 → 提醒管道 → 私聊，不在本方案）。

##### 9.7.2.2 解析与路由

1. **解析**（`conversation.rs` 回合入口，Router 之前）：从消息文本提取 `@<token>`（token = 非 blank 字符序列；支持中文显示名）。匹配顺序：`agent_id` 精确 → `display_name` 唯一精确；**多义或不存在 → 回合直接失败**，给用户明确提示（列出可指名的 agent 或歧义候选），不静默回退到 Router。
2. **路由**：解析命中 → `RouteDecision.execution_role` 直接定为被指名 agent（等价于 Router 分类被用户覆盖），`reason` 记 `mentioned:<agent_id>`；**风险规则、policy 审批、执行组调度照走**——指名只决定「谁回答」，不改变「怎么被允许」。
3. **消息文本**：@ 前缀从发给模型的问题文本中剥离（模型不该看到指令性记号）；原始文本留轨迹。
4. **署名**：回合产出（助手消息、任务轨迹事件）带回答 agent 的 `agent_id` + 显示名；第 1 线按此字段展示署名（接口约定见 9.7.4 节）。

##### 9.7.2.3 明确不做

- 专业 Agent 主动发言进当前会话（D-08：内省候选 → 私聊，另一条链）。
- agent 之间互相 @ / 自由群聊（宪章 4.1）。
- 「@ 所有人」之类广播语义。
- 输入框 @ 补全与署名 UI（第 1 线，等本方案接口约定）。

#### 9.7.3 分期

| 期 | 内容 | 交付 |
|---|---|---|
| M1 | 解析 + 指名路由 + 不存在/歧义明确报错；Red 用例先行（RT-MENTION-01：@名字 由该 agent 回答且署名；RT-MENTION-02：@ 不存在名字有明确提示不静默回退；RT-MENTION-03：指名回合仍走风险补齐与审批闸） | `conversation.rs` / `router.rs`；事件名 `conversation.mention`（DESIGN 10.3 登记，关联会话 ID） |
| M2 | 轨迹与结论署名字段贯通（回合产出与任务事件） | RT-MENTION-04：轨迹含 agent_id 与显示名 |
| M3 | （配合第 1 线）输入框 @ 选择与署名展示联调 | 第 1 线主责 |

#### 9.7.4 对第 1 线的接口约定（已冻结）

1. **识别口径**：`@<token>`，token 到空白符为止；显示名含空格的 agent 以 `agent_id` 指名为准（UI 选择器直接插入 `agent_id`）。
2. **错误反馈**：HTTP 回合响应在指名失败时返回 `400` + `{"error": "…", "candidates": [可指名 agent 列表]}`（**响应体新增字段，不改既有字段与签名**）；UI 端据此提示。
3. **署名展示**：助手消息视图新增 `answered_by { agent_id, display_name }`（可空=非指名回合）；SSE 轨迹事件同字段。

#### 9.7.5 出问题先看

- @ 没生效：`conversation.mention` 事件是否发出 → 匹配是 id 还是 display_name → 是否被歧义/不存在分支拦下。
- 指名回合被拒：看 policy 审批与风险日志（指名不绕过围栏，属预期行为而非 bug）。

#### 9.7.6 变更记录

| 日期 | 变化 | 关联 |
|---|---|---|
| 2026-12-04 | 方案稿新建（#590，待用户批准） | #590、D-08/D-08a、#577 |
| 2026-12-05 | M2 落地：消息视图按任务 Assignment 派生 answered_by{agent_id, display_name}（an-core AgentSignature，bindings 重生成；零 schema 变更），委派回复一律署名（CH-P2 一般原则）；RT-MENTION-04 | #590 |
| 2026-12-04 | 方案随 PR #625 合并获批；M1 落地：`runtime/src/mention.rs`（解析+类型化错误）→ `RouteDecision.preferred_agent`（an-core 纯增量，bindings 重生成）→ `registry.rs acquire_for` 首选参数（指名忙碌只等它不回退、不在组内明确报错 CH-P3）→ `orchestrator.rs` 调用点传提示 → `conversation.rs` 入口解析（失败回合不落消息）→ `router.rs route_mentioned`（跳过模型封闭选择，风险规则与 Policy 闸照走）→ `lib.rs` 400+candidates；RT-MENTION-01~03（integration，conversation 块）+ mention 单测 3 + 租约首选单测 3；事件 `conversation.mention` / `mention_failed` 入 DESIGN 10.3 | #590、#625 |
| 2026-12-05 | 并入 DESIGN 第 9.7 节；状态行改为有效（原文件抬头仍写“方案稿”，与 #625 获批不符） | 决定 2026-12-05-merge-top-level-designs |

---

## 10. 日志与排查

### 10.1 三种输出

| 输出 | 给谁看 | 内容 |
|---|---|---|
| 控制台 | 人 | 简洁的运行信息 |
| **JSON 日志文件** | 程序、脚本、AI | 一行一条记录，字段固定；按天分文件：`logs/agentnexus.jsonl.2026-11-05`，节点在 `~/.agentnexus-node/logs/an-node.jsonl.*` |
| **诊断接口** | 人和程序 | `GET /api/diagnostics`（节点：`/node/diagnostics`）：最近 100 条问题、按错误码统计、执行组状态、节点状态、模型连通性。界面「诊断」页显示的就是它 |

内存中保留最近 500 条 WARN / ERROR，供诊断接口查询。文件日志初始化失败时不阻止服务启动，保留控制台与内存诊断，并记录 `log.file_unavailable`（WARN）；本次进程不自动重试文件日志。`log.file` 由共用日志组件仅在文件writer和订阅器安装成功后记录一次，表示初始化时文件日志可用；未启用、降级或重复初始化不记录该成功事件。服务监听就绪仍以 `server.started` 为准。

### 10.2 每条记录的固定字段

| 字段 | 含义 | 例子 |
|---|---|---|
| `event` | 发生了什么，格式"模块.动作" | `task.status`、`acp.permission` |
| `code` | 错误码（只在出问题时有）。`E_` 开头是错误，`W_` 开头是警告 | `E_ACP_HANDSHAKE` |
| `conv_id` | 会话 | |
| `task_id` | 任务。**AgentNexus 和节点用同一个 task_id**，跨电脑的问题也能串起来查 | |
| `agent_id` | agent | `hermes@office-pc` |
| `node_id` | 节点 | |
| `elapsed_ms` | 耗时 | |

### 10.3 事件清单

| 模块 | 事件 | 什么时候记录 |
|---|---|---|
| 启动 | `server.started`、`log.file`、`log.file_unavailable`、`agent.registered`、`agent.detected`、`agent.not_installed`、`pool.resolved`、`pool.invalid`、`config.unknown_key`、`task.interrupted`、`llm.connected`、`llm.unreachable` | 启动时的状态和配置问题 |
| 对话 | `conversation.turn`、`conversation.reply`、`conversation.reply_stream_failed`、`conversation.reply_failed`、`conversation.config`、`conversation.risk_restored`、`conversation.mention`、`conversation.mention_failed`、`conversation.view_decision` | 每轮对话一条（决策、角色、任务、尝试次数、耗时）；直接回答的生成（是否流式、字数、耗时）；启动时的审查模式；`risk_restored`：回答缺风险提示已由程序补齐（`conv_id`、`restored`=补齐条数，CH-G2c）；`mention`：用户 @ 指名专业 Agent（`conv_id`、`agent_id`，#590 M1）；`mention_failed`（INFO）：指名解析失败回合被拒（不存在/歧义，`conv_id`，CH-P3 不静默回退，HTTP 400 带候选列表）；`view_decision`：展示决策「文字还是图表」每次一条（#604 G1，第 4 线；`conv_id`、`task_id` 可空、`rule`、`candidates`、`chosen`、`outcome`（`card`/`text`/`rejected`/`model_failed`/`source_error`）、`view_id` 仅 `card` 时有；V8/CH-G3 留痕，卡片本体随消息落库以 `view_id` 关联，事件不带编译后的组件摘要） |
| 会话资料 | `session.materials` | 回答路径注入会话资料时一条（conversation-memory 5.1/5.2a/5.2b）：`selected`（任务回执）、`memories`（fact 记忆）、`style`（生效风格卡）、`skipped`（来源 id 与原因，如 `revoked`、`missing`、`timeout`、`expired`、`draft`、`not_effective`、`over_limit`）、`chars`、`style_chars`；#346 片4b（REQ-06）补 `occasion`（新会话 / 会话续问，程序按状态判断）与 `why`（各段入选原因码 `receipts:in_window`、`memories:effective_fact`、`style:effective_style`、`findings:related_gate`，分号分隔）；`exec_chars`、`exec_injected`；#364（R-20261126-L1）委派成功的执行资料埋点；#511（R-20261127-M8）起发射点与口径：**注入/扣留事实在执行处发**（orchestrator `run_on_group` 按执行者类型：`task_id`、`conv_id`、`agent_kind`、`exec_injected`、`reason`（`injected`＝本机执行者已注入 / `external_withheld`＝外部 A2A 扣留）、`exec_chars`）；**委派处只对「永远不会有注入」的结局发**（conversation.rs：`reason`（`switch_off`＝开关未启用 / `empty`＝无资料 / `role_skipped`＝路由角色非 general，S6 闸门拦下）、`exec_injected=false`）；只记量与原因，不记资料正文与用户正文 |
| 会话资料（执行） | `session.materials.exec`、`task.exec_material_withheld` | 委派/执行路径的执行资料埋点（#364/#360/#511，R-20261127-M8 口径）。`session.materials.exec` 两处发射：执行处 `run_on_group` 按执行者类型发注入/扣留事实（`task_id`、`conv_id`、`agent_kind`、`exec_injected`、`reason`=`injected`/`external_withheld`、`exec_chars`）；委派处只对「永远不会有注入」发（`reason`=`switch_off`/`empty`/`role_skipped`、`exec_injected=false`）。`task.exec_material_withheld`：外部 A2A 扣留执行资料块（`task_id`、`agent_kind`，#360）。只记量与原因，不记资料正文 |
| 会话资料（撤回清扫） | `materials.context.cleaned`、`materials.context.cleanup_failed`、`materials.impact.record_failed` | 个人记忆撤回的清扫与留痕（#436/#501）。`cleaned`：已从未终态任务 context 清扫（`memory_id`、`tasks`=清扫任务数）；`cleanup_failed`（WARN）：清扫失败不阻断撤回（`memory_id`、`error`）；`record_failed`（WARN）：撤回影响留痕失败，本轮不受影响（`error`） |
| 历史 | `history.message_deleted` | 个人会话消息硬删除时一条（#515 / REQ-05 审计面，写入 events 表）：`message_id`、`conversation_id`、`principal`；只记 id 与归属，不记正文 |
| 身份与授权 | `identity.fixture_dropped`、`identity.evidence_revoked`、`identity.events_owner_map_failed` | 身份层（#397 P2/S1～S3）：生产模式不采信夹具头一条（WARN，`identity.fixture_dropped`）；证据授权撤回一条（INFO，`evidence`、`conv_id`、`task_id`、`principal`=被撤者、`operator`=操作者，同时发撤回事件到事件总线供读模型失效缓存，A7 下半）；事件流归属映射读取失败按空处理（fail-closed，WARN，`error`）。只记 id 与归属，不记正文 |
| 回答留痕 | `answer.materials.record_failed` | 回答级资料留痕写库失败时一条（WARN，`conv_id`、`error`；#534，本轮回答不受影响） |
| Agent 目录 | `agent.command_from_path` | 裸命令名经宿主 PATH 定位（目录候选未命中的迁移期兜底）时一条（WARN，`command`；#486 / K5，期满翻转拒绝随里程碑拍板） |
| 模型 | `llm.request_failed`、`llm.format_retry`、`llm.structured_failed`、`llm.structured_ok`（debug 级别） | 请求失败、格式不合格重试、最终失败 |
| Agent 排查 | `agent.diagnose`、`agent.diagnose_unmatched`、`agent.diagnose_sent` | 一次排查（分类、命中的结论数）；没有命中任何规则时只记分类和错误输出的长度，不记内容；第 4 层发给帮手时记帮手、内容摘要和长度（`task_id` 为 DLP 映射的作用域），不记内容 |
| Agent 配置 | `agent.config_proposed`、`agent.config_applied`、`agent.config_reverted`、`agent.config_rejected`、`agent.managed_invalid`、`agent.env_missing` | 托管配置的提议、确认、撤销、被拒（凭证错误 / 过期）；托管文件读取失败；托管 agent 引用的环境变量没有设置 |
| 前台提速 | `llm.escalated`、`route.risk_raised`、`route.class_from_tools` | 不思考的判断可疑、开思考重判一次（`schema`、`reason`：format / high_risk / no_agent、`fast_ms`、`total_ms`）；规则把路由风险调高；按工具清单改写了 general 任务的类别（`from`、`to`、`tools`） |
| HTTP入口 | `http.host_rejected` | Host 校验拒绝时记录 WARN，带 `code=E_HTTP_HOST`、`method`、不含查询串且最多200字符的 `path` 摘要、最多100字符的首个 `host` 摘要；请求尚无任务，`task_id` 为空。不记录请求体或其他请求头；独立 MOM 使用 `logs/an-mom.jsonl.*` |
| 规则 | `policy.reject` | 没有可用 agent，拒绝派发 |
| 准入 | `admission.preadmitted`、`admission.submitted`、`admission.clarified`、`admission.scored`、`admission.contracted`、`admission.approved`、`admission.activated`、`admission.rejected`、`admission.check`、`admission.warning`、`admission.downgraded`、`admission.revoked`、`admission.sampled`、`admission.bound` | agent 准入协议（E3）每次状态变化一条，带 `agent_id`；同名事件同时写入 `admission_events` 审计表。approve 请求体 `approver` 与请求身份不一致时记一条（WARN，`admission.approver_mismatch`，只记 `agent_id`、`claimed`、`approver`），审批人一律取请求身份（#732，契约 B5/B8），不影响审计表事件 |
| 准入（编排器） | `admission.result_rejected`、`admission.tasks_aborted` | 凭证已作废时丢弃 agent 交回的结果（带 `task_id`、`epoch`）；撤权时中止该 agent 进行中的任务（带中止数与耗时） |
| 任务 | `task.status`、`task.status_conflict`、`task.human_review_verdict`、`task.template_split`、`task.template_branch_done`、`task.template_join` | 每次状态变化一条（FAILED 为 ERROR 级别，NEEDS_HUMAN 为 WARN）；状态已被改掉、这次变化被拒绝时记 `task.status_conflict`（WARN，带期望状态和实际状态）；人工验收判定记 `task.human_review_verdict`（`verdict=accept\|reject`、可选 `rework`、`note`、`task_id`）；WP4 模板拆分/分支终态/汇合分别记 `task.template_split`（`template_id`、分支数）、`task.template_branch_done`（`branch_id`、`status`）、`task.template_join`（`complete`、`missing_branches`），均带 `task_id` |
| 执行组 | `pool.wait`、`pool.member_missing`（debug） | 都在忙需要排队；配置的成员还没连上 |
| 执行 | `task.no_agent`、`agent.run_start`、`agent.run_end`、`agent.run_failed`、`agent.process_group_killed` | 分配和执行；`agent.process_group_killed` 记录子进程组被清理（`reason`：cancelled / timeout / exited_with_leftovers） |
| ACP | `acp.permission`、`acp.finished`、`acp.handshake_failed`、`acp.runtime_error`、`acp.timeout` | |
| Agent 目录 | `agent.probe` | 通过 `/api/agents/probe` 做的一次握手检测：`agent_id`、分类 `kind`、是否已注册 |
| 质检 | `review.verdict`、`review.failed` | |
| 外发检查 | `egress.started`、`egress.evaluate`、`egress.blocked`、`egress.guard_unavailable`、`egress.restore_unavailable`、`egress.revoked`、`egress.revoke_failed`、`config.egress` | 每次判定一条 `egress.evaluate`（决策、原因码、request_id、耗时，不含正文）；enforce 拦截时 `egress.blocked`（WARN）；DLP 不可用 ERROR；启动时外发路径未登记 `config.egress`（WARN）。见 `docs/mcp/DLP_EGRESS_DEPLOYMENT.md`。`egress.revoked` / `egress.revoke_failed`：AG.5 排查用完后撤销 Token 映射的结果；`agent.a2a_egress_pass`：外部 A2A 委派内容已过出站检查（INFO，`task_id`、`agent_id`）；`agent.a2a_egress_audit_allow`：audit 模式检查未过仍放行原文（WARN，`task_id`、`agent_id`、`verdicts`、`failures`） |
| 模拟运行控制 | `world.run.warmup`、`world.run.play`、`world.run.pause`、`world.run.stopped`、`world.run.rerun` | 模拟世界的运行控制与回放（D-103、D-107～D-111，[WORLD_ADAPTER 第 4.6 节](mom/WORLD_ADAPTER.md)）：人发起预热、运行或调速、暂停、重跑各一条（`world_id`、`run_id`、`profile`、`from_minute`、`ratio`、`until_minute`、发起人；重跑带 `rerun_of`）；停止一条（`to_minute`、`stop_reason`、出错时 `code`）。每分钟提交不单独记，出错时记一条 |
| 连接器 | `connector.unregistered`、`connector.credential_missing` | World Adapter / an-mom 连接器装配（#487 / K7 拍板）。`unregistered`（WARN，`connector`、`path`）：relos 未注册进连接器注册表，迁移期回退旧配置（先告警，期满翻转拒绝）；`credential_missing`（WARN，`connector`）：凭据引用的 env 未设置，将以无凭据调用 |
| 存储 | `store.newer_schema` | 打开「更新版本写过的库」时一条（WARN，`lib_version`、`binary_version`）：个人记忆等新表数据在本程序不可读写 |
| 节点（AgentNexus 侧） | `discovery.found`、`discovery.removed`、`discovery.unavailable`、`node.paired`、`node.pair_failed`、`node.unpaired`、`node.online`、`node.offline`、`node.auth_failed`、`node.run_start`、`node.run_end` | 上线 / 离线只在状态变化时记录，避免刷屏 |
| 节点（节点侧） | `node.advertised`、`node.advertise_failed`、`node.code_rotated`、`node.paired`、`node.pair_failed`、`node.auth_failed`、`node.busy`、`node.run_start`、`node.run_end`、`node.run_failed`、`node.run_cancelled`、`node.state_save_failed` | |

补充事件（后端配置、调度与存储）：

| 模块 | 事件 | 什么时候记录 |
|---|---|---|
| 对话 | `conversation.queued` | 对话进入处理队列 |
| 存储 | `store.event_batch`、`store.read_slow` | 批量落库与超过阈值的读取 |
| 后端 | `llm.backend_probe`、`llm.backend_probe_failed`、`config.backends` | 后端探测和配置加载 |
| 模型 | `llm.call`、`llm.context_trim`、`llm.breaker`、`llm.retry`、`llm.truncated_retry`、`llm.ratelimit` | 调用结果、裁剪、熔断、重试和限速 |
| 槽位 | `llm.slot_acquire`、`llm.slot_release`、`llm.slots_mismatch` | 槽位申请、归还和配置不匹配 |

### 10.4 错误码清单

| 错误码 | 含义 | 常见原因 / 怎么办 |
|---|---|---|
| `E_LLM_UNREACHABLE` | 连不上模型服务 | llama.cpp 没启动，或 `[llm] base_url` 写错 |
| `E_LLM_HTTP` | 模型服务返回错误 | 常见于不支持当前的 `structured_mode`，换一种试试 |
| `E_LLM_FORMAT` | 重试后格式仍不合格 | 换更大的模型，或改用 `json_schema` 模式；看路由日志里的原始输出 |
| `W_LLM_FORMAT_RETRY` | 格式不合格，已自动重试 | 偶尔出现正常；频繁出现说明模型偏小 |
| `E_LLM_TIMEOUT` | 等模型超时（连接 / 首 token / token 间隔 / 总时长） | 看 `llm.call` 的 `outcome`：`timeout_first_token` 多半是排队或提示词太长，`timeout_idle` 是生成中途卡住 |
| `E_LLM_CONTEXT` | 请求超过模型上下文 | 提示词太长；上下文预算（pre-M3.4）会自动裁剪，仍出现请检查 `context_tokens` 配置 |
| `W_LLM_RATE_LIMITED` | 云端返回 429，按 `Retry-After` 退避重试 | 调低 `rpm` / `max_inflight` |
| `E_LLM_TRUNCATED` | 输出被 `max_tokens` 截断，放大一次仍不够 | 调大 `[llm].max_tokens`，或缩短要求输出的内容 |
| `E_LLM_STREAM` | 流式响应中途断开 | 服务端崩溃或网络中断；会自动重试 |
| `E_LLM_BREAKER` | 后端连续失败，熔断中，快速失败 | 先看前面几条失败原因；熔断 10 秒后自动试探恢复 |
| `E_LLM_BUSY` | 后端繁忙：排队等不到空闲槽位 / 并发许可 | 看诊断页的槽位占用；前台槽位不够就增加 `interactive_slots`，或换云端后端；排队期限用 `queue_secs` 调整 |
| `W_LLM_SLOTS_MISMATCH` | 配置的 `slots` 和 llama-server 实际槽位数（`-np`）不一致 | 改 `[backends.*] slots` 或重启 llama-server，使两边一致 |
| `W_LLM_CONTEXT_TRIM` | 提示词超过上下文预算，已裁剪（丢旧历史 / 长消息保留头尾） | 看 `llm.context_trim`：丢了几条、截断了几条；经常出现说明会话太长或 `context_tokens` 太小 |
| `W_LLM_RETRY` | 模型调用失败，已按退避重试 | 偶尔出现正常；频繁出现看 `llm.call` 的 `outcome` |
| `E_UNKNOWN_BACKEND` | 请求的后端不在已配置清单里 | MOM World Adapter 描述符里的 backend 名与 `[backends.*]` 不一致（404 返回 `{error, backend}`）；改配置或描述符 |
| `E_HTTP_HOST` | HTTP authority 不在允许范围内（403） | 检查本机 Host 与实际监听端口；查看 `http.host_rejected`。不以放宽规则解决，不代表身份认证失败 |
| `E_ROUTE_NO_AGENT` | 这类工作没有可用的 agent | 看错误信息里每个成员的原因：未安装、节点离线…… |
| `E_POOL_CONFIG` | 执行组配置错误 | 成员类型或角色不一致；或 `[agents.assign]` 角色名写错 |
| `W_POOL_WAIT` | 执行组都在忙，任务排队 | 经常出现说明需要加备份或调大并发 |
| `W_POOL_MEMBER_MISSING` | 配置的成员还不存在 | 节点还没连上，或 id 写错（「诊断」页有准确的 id） |
| `E_AGENT_NOT_INSTALLED` | agent 命令找不到 | 安装它，或修正 `command` |
| `E_AGENT_MANAGED_INVALID` | 托管配置文件 `agents.managed.toml` 读不出来或格式错误；启动时忽略其中内容，不覆盖它 | 修好或删掉这个文件后重启 |
| `E_AGENT_SPAWN` | agent 进程启动失败 | 权限、依赖问题 |
| `E_AGENT_TIMEOUT` | agent 超时 | 调大 `timeout_secs`，或拆小任务 |
| `E_AGENT_RUNTIME` | agent 执行出错（其他） | 看错误信息 |
| `E_ACP_HANDSHAKE` | ACP 握手失败 | 命令不是 ACP 模式（例如少了 `acp` 参数），或 agent 一启动就崩溃 |
| `E_ACP_RUNTIME` | ACP 执行中出错 | 看 agent 自己的日志 |
| `E_ACP_STOP` | agent 非正常结束 | 拒绝执行、超出 token 等，错误信息里有原因 |
| `E_REVIEW_FAILED` | 审查本身失败 | 通常是模型格式问题，任务会进入"待人工" |
| `E_TASK_TIMEOUT` | 任务超时（从第一次分到 agent 开始计时，排队不算） | 调大 `task_timeout_secs` |
| `E_ADMISSION_STATE` | 准入协议步骤顺序不对（例如未澄清就打分、Trusted 未审批就激活） | 按 S1→S7 顺序调用；Trusted 先人工审批 |
| `E_ADMISSION_INVALID` | 准入输入不合法（agent_id 格式、未知能力维度、分数超出 0–1、契约角色不对） | 按错误信息修正 Card 或分数 |
| `E_AGENT_REVOKED` | agent 已被撤权或凭证代际已作废，结果不被接受 | 查看 `admission_events`；需要恢复时重新走准入 |
| `E_NODE_UNREACHABLE` | 连不上节点 / 执行中断开 | 节点没运行、网络不通、防火墙挡了端口 |
| `E_NODE_AUTH` | 节点不认令牌 | 节点数据被清掉了，重新配对 |
| `E_NODE_PAIR` | 配对失败 | 配对码错误或过期，看节点上显示的最新配对码 |
| `E_NODE_BUSY` | 节点上的 agent 已满 | 多个 AgentNexus 共用一个节点时可能出现 |
| `E_NODE_AGENT_NOT_FOUND` | 节点上没有这个 agent | 节点重新配置过，等下一次心跳刷新 |
| `E_NODE_PROTOCOL` | 节点返回了看不懂的内容 | 版本不一致，升级两边 |
| `W_NODE_OFFLINE` | 节点离线 | |
| `W_DISCOVERY` | 局域网发现不可用 | 网络不支持组播，改用"按地址添加" |
| `W_CONFIG_UNKNOWN_KEY` | 配置里有不认识的字段，已忽略 | 多半是拼写错误或旧版本写法（例如旧的 `[agents.prefer]`） |
| `W_STORE_READ_SLOW` | 一次数据库读取超过 50ms | 看 `store.read_slow` 的 `op` 和 `ms`；事件写入已改成批量，若仍频繁出现再看磁盘 |

MCP 错误码见 [MCP 错误码表](mcp/DESIGN.md#错误码)，覆盖配置、连接、权限、协议、参数、工具执行与输出校验。

外发检查错误码（`[egress]`，见 [部署与使用说明](mcp/DLP_EGRESS_DEPLOYMENT.md)）：

| 错误码 | 含义 | 常见原因 / 怎么办 |
|---|---|---|
| `E_EGRESS_BLOCKED` | 外发检查判定 BLOCK，工具没有调用 / 模型请求没有发出 | 内容含凭证、目的地未登记等；按 `request_id` 与原因码复核，凭证需轮换 |
| `E_EGRESS_REVIEW` | 含机密信息，需要人工审批，没有发出 | 目前没有审批流（第三阶段），请改写内容后重试 |
| `E_EGRESS_UNAVAILABLE` | 外发检查服务超时、崩溃或返回不合规；enforce 下按 fail closed 处理 | 看 `egress.guard_unavailable` 的原因；DLP 会在下次调用时自动重新拉起 |
| `W_EGRESS_UNBOUND` | 外发路径（联网工具、HTTP MCP 工具、云端 LLM 后端）没有登记绑定 | audit 下只警告；切换到 enforce 前必须补齐，否则拒绝启动 |

### 10.5 排查示例

```bash
# 某个任务的完整时间线（AgentNexus 和节点的日志都可以这样查）
jq -c 'select(.task_id == "task-xxxx") | [.timestamp, .event, .status, .code]' logs/agentnexus.jsonl.*

# 所有错误，按错误码统计
jq -r 'select(.code != null) | .code' logs/agentnexus.jsonl.* | sort | uniq -c | sort -rn

# 当前状态一览（与界面「诊断」页相同）
curl -s http://127.0.0.1:8787/api/diagnostics | jq
```

---

## 11. 数据与接口

### 11.1 数据库（SQLite）

库文件头用 `PRAGMA user_version` 记 schema 版本：新代码打开旧库自动升级；打开「更新版本的程序写过的库」记 `store.newer_schema`（WARN）并停写个人记忆等新表（守卫，见 10.3 存储）。

主库 `[server] db_path`（默认 `data/agentnexus.db`），建表在 `crates/runtime/src/store.rs`：

| 表 | 内容 | 所属特性 |
|---|---|---|
| `conversations` | 会话 | 执行引擎 |
| `messages` | 消息（可关联任务；`card_json` 存对话卡片） | 执行引擎 |
| `tasks` | 任务：目标、角色、状态、路由、规则结论、结果、审查意见、背景信息；`parent_id` 关联拆分出的子任务（WP4）；`exec_material` 存委派执行资料快照（#360：submit 时点快照，批准 / 重试 / 续跑注入本机执行者，撤回清扫覆盖） | 执行引擎 |
| `events` | 任务事件（界面的时间线） | 执行引擎 |
| `route_logs` | 每轮对话的决策记录（含模型原始输出），用于调试和积累评测集 | 执行引擎 |
| `nodes` | 已配对的节点：地址、令牌、最后一次上报的 agent 列表 | 跨机器节点 |
| `routing_feedback` | 用户对派发结果的纠错反馈 | 对话前台与派发（M1） |
| `agent_admission`、`admission_events` | 外部 agent 准入记录与审计 | Agent 准入 |
| `introspection_jobs`、`introspection_findings`、`introspection_pushes`、`introspection_labels` | 内省任务、结论、推送、标注 | 业务内省 |
| `app_state` | 通用键值状态 | 共用 |
| `desktop_client_operations` | 桌面受理幂等 | AI 桌面（B1） |
| `desktop_conversation_task_links`、`desktop_preferences` | 会话与任务关联、基础偏好 | AI 桌面（B3） |
| `desktop_evidence`、`desktop_evidence_grants` | 证据与访问授权 | AI 桌面（C1） |
| `desktop_approvals` | 任务级动作审批（每任务一行当前方案，绑定 `revision`，记录 `decided_by`） | AI 桌面（C2） |
| `desktop_attention_items`、`desktop_attention_prefs` | 主动提醒队列与静音偏好 | AI 桌面（C2） |
| `desktop_voice_sessions`、`desktop_handoff` | 语音会话；跨端续接草稿 | AI 桌面（D） |
| `desktop_memories` | 个人记忆（保存、纠正、撤回；按说话人作用域） | AI 桌面（T-78）、分层记忆（5.2a） |
| `materials_injections`、`message_corrections` | 会话资料注入留痕（层 / 来源 id / 会话 / section / 时间，REQ-05/06）；消息更正注记（原文不改写，随消息删除） | conversation-memory（5.1/#346 片4a） |
| `answer_materials` | 回答级「本次参考了」：按回答消息 id 记来源层 / 来源 id / 标题 / 时间 / 待核实标注（只记元信息不含正文；历史条目保留，撤回 / 过期查询时标 status） | conversation-memory（5.1，#534 / CH-G1/G5） |
| `desktop_assistant_messages`、`desktop_assistant_read_ids` | 助理消息与已读状态（T-73；read_ids 以 `(user_id, id)` 为主键） | AI 桌面（T-73） |
| `desktop_task_link_audits` | 任务关联修正审计（T-99） | AI 桌面（T-99） |
| `desktop_drafts` | 工作区草稿（服务端权威，乐观版本） | AI 桌面（T-86） |

MOM 用独立的库，不与主库混用：主程序在本机监听时用主库同目录的 `*.mom.db`（MOM 引擎：`mom_snapshot`、`mom_events`、`mom_cursors`，建表在 `crates/runtime/src/mom/engine.rs`）；开启 `[mom] chat_bridge` 时另用 `*.ops.db`（运营频道发布器：`ops_meta`、`ops_cases`、`ops_posts`、`ops_skips`，建表在 `crates/runtime/src/mom/ops_desk.rs`）。独立的 `an-mom` 默认用 `data/mom.db`。

### 11.2 AgentNexus 接口

| 方法 | 路径 | 作用 |
|---|---|---|
| GET | `/api/health` | 模型连通性、agent 列表 |
| GET | `/api/agents` | agent 能力卡片 |
| GET / POST | `/api/conversations` | 会话列表 / 新建 |
| GET / POST | `/api/conversations/{id}/messages` | 消息列表 / 发消息 `{"text"}`。列表里每条消息多一个 `card`（AG.4 对话里的卡片：发现 / 选择 / 引导 / 确认 / 结果；没有卡片为 null）。卡片存在 `messages.card_json`，送给模型的历史只用 `content`，卡片数据（含确认凭证）不进模型上下文 |
| POST | `/api/conversations/{id}/agent-proposals` | 在会话里生成确认卡（AG.4：选择卡点选、结果卡撤销时用），请求体同 `/api/agents/proposals`；只校验不写配置，确认仍要凭证。从对话发起的提议确认后，结果卡写回原会话，原确认卡标记为 applied / expired |
| GET | `/api/tasks?conversation_id=` | 任务列表 |
| GET | `/api/tasks/{id}` | 任务详情 + 事件 |
| POST | `/api/tasks/{id}/cancel`、`/approve` | 取消 / 批准 |
| GET | `/api/route-logs` | 路由日志 |
| GET | `/api/events?conversation_id=` | 实时事件流（SSE） |
| GET | `/api/nodes` | 发现的节点 + 已配对节点 |
| POST | `/api/nodes/pair` | 配对 `{"address", "code"}`；地址可以只写 IP，会自动补成 `http://IP:7788` |
| GET | `/api/agents/catalog` | 预设 agent 目录：用途、安装步骤、登录方式、依赖说明，以及本机状态（未安装 / 已安装未注册 / 已注册）和连接状态（AG.1，只读） |
| POST | `/api/agents/probe` | 握手检测 `{"id"}`（只接受 id，多余字段返回 422）：目录内或已注册的 ACP agent；结果分类 ok / not_installed / needs_login / missing_dependency / handshake_failed / timeout；其他 id 返回 404。超时 10 秒，同一 agent 不并发，全局最多 2 个（AG.1，只读） |
| POST | `/api/agents/diagnose` | 排查（AG.5 第 1～3 层）`{"id"}`：先握手检测，再做只读的本机体检（服务 / 登录 shell 能否找到命令、需要时 `node --version`、凭证文件是否存在），按已知问题规则给出大白话结论和修复步骤。只运行写死的命令（每条 5 秒超时、按进程组清理），登录 shell 检查只对目录预设命令做；不读凭证内容；不外发。结果里附诊断包 `package`（第 3 层）：本机确定性处理（家目录换成 `~`、用户名和主机名替换、环境变量只留名字）；开启了 `[egress]`（audit 或 enforce）时再经 DLP 检查（渠道 clipboard，真实工具尚未支持该渠道时按"未经检查"给出本机处理版本），用完即撤销；没配置时照样给出并注明"未经外发脱敏检查" |
| POST | `/api/agents/diagnose/preview` | 排查第 4 层 `{"id","helper"}`：帮手必须是已注册、已启用、已连通、不是出问题的那个 ACP 助手（否则 409 / 404）；必须开启了 `[egress]`（audit 或 enforce，复用同一个外发检查守卫；不论哪种模式，这里都只在 `ready_to_send` 时发送）。把诊断包交给 DLP 评估（渠道 agent、目的地 `agent:<帮手>`），只有 `ready_to_send` 才返回预览：将发送的完整内容（固定说明 + 脱敏文本，一字不差）、目的地说明和一次性同意凭证（5 分钟有效）。DLP 拦下、要求人工、不可用都返回 409 和大白话原因。这一步不发送 |
| POST | `/api/agents/diagnose/send` | 排查第 4 层 `{"consent_id","consent_token"}`：凭证错误 403、已用过或不存在 404、过期 410、正在发送另一次 409。发送服务端保存的那份内容：用帮手配置另起临时实例，权限一律拒绝、空的临时工作目录、不进任务队列，单次 120 秒（超时 504），全局同时 1 个。回复用 DLP 还原（context local_ui）后只用于显示；结束后撤销映射 |
| GET | `/api/agents/config` | 托管配置概况（AG.3，只读）：托管内容、能否撤销、config.toml 里写了的 agent 和角色、当前执行组、托管文件读取错误 |
| POST | `/api/agents/proposals` | 提议修改 agent 配置（AG.2）：`{"kind": "add_preset" / "add_custom" / "set_default" / "disable" / "enable" / "remove" / "revert", ...}`。只校验不写入，返回说明、警告、修改前后的托管文件内容和一次性确认凭证（10 分钟有效）。与 config.toml 冲突、没有可撤销版本、托管文件损坏时返回 409；请求不合格（例如环境变量写了明文值、执行组类型不一致）返回 422 |
| POST | `/api/agents/proposals/{id}/apply` | 确认提议 `{"token"}`：凭证错误 403、过期 410；成功后写入托管文件 `agents.managed.toml`（数据库同目录，保留 10 个历史版本）并立即生效，返回新接入 agent 的握手检测结果 |
| DELETE | `/api/nodes/{id}` | 解除配对 |
| GET | `/api/diagnostics` | 诊断 |

错误统一返回 `{"error": "说明"}`，说明里带错误码。

上表只列执行引擎的接口。其他接口组见各特性的权威设计：

| 路径前缀 | 特性 | 权威设计 |
|---|---|---|
| `/api/capabilities` | MCP 能力目录 | [mcp/DESIGN.md](mcp/DESIGN.md) |
| `/api/feedback` | 派发纠错反馈；必填 `message_id`（须指向已存在的消息，不存在返回 404 且不写库，#823）、`original_action`、`correct_action` | [PLAN.md](PLAN.md) M1 |
| `/api/admission/*` | Agent 准入 | 本文末尾附节、第 10.4 节错误码 |
| `/api/introspection/*` | 业务内省 | [memory/INTROSPECTION_PLAN.md](memory/INTROSPECTION_PLAN.md) |
| `/api/desktop/*` | AI 桌面 | [ai-desktop/DESIGN.md](ai-desktop/DESIGN.md) |
| `/api/mom/*` | MOM、DES 仿真、运营桌面与运营频道 | [mom/IMPLEMENTATION.md](mom/IMPLEMENTATION.md)、[mom/DES_CLOSED_LOOP.md](mom/DES_CLOSED_LOOP.md)、[mom/OPS_DESK.md](mom/OPS_DESK.md) |
| `/api/world/*` | World Adapter | [mom/WORLD_ADAPTER.md](mom/WORLD_ADAPTER.md)、[contracts/connector.md](contracts/connector.md)（描述符与健康探测，#488） |

### 11.3 界面

右侧四个页签：

| 页签 | 内容 |
|---|---|
| 任务 | 任务卡片：路由、规则结论、事件时间线、结果、产物、证据、审查意见；取消 / 批准按钮 |
| 节点 | 已配对节点（在线状态、agent、解除配对）；局域网中发现的节点（输入配对码）；按地址添加 |
| 诊断 | 模型、执行组、问题统计、最近问题；"复制诊断信息"按钮 |
| 路由日志 | 每轮对话的决策和模型原始输出 |

左下角列出所有 agent：名称、角色、种类（内置 / CLI / ACP / 节点），不可用的悬停可看原因。

---

## 12. 配置一览

`config.toml`（模板 `config.example.toml`）。除 `[llm]` 外都有默认值。**配置里出现不认识的字段时，启动日志会警告**（`W_CONFIG_UNKNOWN_KEY`），避免写错了却不知道。

| 段 | 配置项 | 默认值 | 说明 |
|---|---|---|---|
| `[server]` | `bind` / `db_path` / `static_dir` | `127.0.0.1:8787` / `data/agentnexus.db` / `web/dist` | |
| `[llm]` | `base_url`、`model` | 必填 | 例如 `http://127.0.0.1:8098/v1` |
| | `structured_mode` | `json_schema` | 见第 9 节 |
| | `max_retries` / `timeout_secs` / `temperature` | 2 / 180 / 0.2 | |
| | `decision_max_tokens` | 768 | 决策类结构化调用（turn_decision / route_decision / view_choice）的输出 token 上限（#735）：正常输出只有几十～几百 token（schema 字段有界），写满说明在空转。soak 证据：turn_decision 曾写满 4096 token 空转 204–301 秒 |
| | `generation_timeout_secs` | 不写 | 前台生成总时长上限（秒，从第一个 token 起算；#735）：不写默认前台 150 秒、后台不限；慢速吐 token 不停的调用被掐断并走既有 E_LLM_TIMEOUT。`[backends.<名>]` 不单独配置 |
| `[models]` | `conversation` / `reply` / `router` / `general` / `reviewer` | 空 | 按角色指定模型；`reply` 不填时与 `conversation` 相同 |
| `[conversation]` | `review_requests` | `reviewer` | 用户审查请求的处理方式：`reviewer` / `direct` / `auto`，见 7.7 节 |
| | `stream_replies` | true | 直接回答时边生成边显示 |
| | `agent_management` | false | AG.4 对话里管理助手（"把 Cursor 接进来"等）。会给前台判断加上 manage_agents 和三个枚举字段，评测达标前保持关闭 |
| | `risk_rules` | false | 前台提速实验 B：路由后按关键词把风险只升不降（见 PLAN 的 FT 一节） |
| | `route_class_questions` | false | 前台提速实验 FT.5（Q）：路由回答 `needs_data_tools`（计算、查时间、列出或读取工作目录文件、联网搜索算；保存结果的 write_file 不算）和 `needs_document` 两个是/否问题，由代码算出 L1–L4（否否 L1、是否 L2、否是 L3、是是 L4）。`RouteDecision` 和 Policy 不变；与是否思考无关 |
| | `route_class_from_tools` | false | 前台提速实验 FT.5b（T）：只对 general 任务，按路由列出的工具清单重算类别：有 `write_file` 以外的工具 = 要取数；有 `write_file` 或模型给 L3/L4 = 要文档。提示词和请求不变；改写时记 `route.class_from_tools`。理由见 DECISIONS.md 第 43 条 |
| `[backends.<名>]` | `front_structured_thinking` / `front_reason_first` / `front_thinking_escalation` | 不写 | 前台判断不思考；不思考时先写依据（A）；可疑时开思考重判一次（D）。A、D 只在关思考时生效 |
| `[backends.<名>]` | `api_key_env` | 不写 | 保存该后端密钥的**环境变量名**（密钥只从环境变量读取，配置文件里不写明文；#493 / 连接器契约 K7 env 形态） |
| `[agents.general]` | `max_steps` / `max_concurrent` / `workspace_dir` | 6 / 4 / `workspace/files` | |
| `[agents.general]` | `report_max_searches` / `report_parallel` | 6 / 3 | 研究报告（见 9.5）：检索去重后上限；同时写作的章节数 |
| `[agents.reviewer]` | `enabled` | true | 关闭后所有任务跳过质检 |
| `[agents.coding]` | `command` / `args` / `workdir` / `timeout_secs` / `max_concurrent` | `codex` / 见模板 / `workspace/code` / 900 / 1 | Codex CLI |
| `[agents.assign]` | `<角色> = "id"` 或 `["id", …]` | 空 | 执行组，见第 7.3 节 |
| `[acp]` | `auto_detect` | true | 自动发现本机 agent |
| `[[acp.agents]]` | `id`、`command`、`role` | 必填 | 自定义 ACP agent 的最少配置 |
| | `args` / `env` / `name` | 空 / 空 / 等于 id | |
| | `agent_type` | 命令的文件名 | 例如 `~/bin/hermes` → `hermes` |
| | `max_concurrent` / `timeout_secs` / `permission` | 1 / 1800 / `allow_all` | |
| | `workdir` | 按角色 | coding 用代码目录，其他用文件目录 |
| `[nodes]` | `discovery` / `refresh_secs` | true / 15 | |
| `[logging]` | `dir` / `level` | `logs` / `info` | `dir` 留空表示不写文件；环境变量 `RUST_LOG` 优先 |
| `[orchestrator]` | `max_review_rounds` / `history_messages` / `task_timeout_secs` / `approval_risk` | 1 / 12 / 1800 / `high` | |

---

## 13. 安全

| 风险 | 已有措施 | 还没解决的 |
|---|---|---|
| 模型编造不存在的 agent / 工具 | 选项写死成枚举 + 业务检查 | — |
| 文件工具越界 | 只能访问工作目录，拒绝绝对路径和 `..` 越界 | 没检查符号链接 |
| 高风险操作自动执行 | 风险达到 `approval_risk` 必须人工批准 | 风险等级来自模型判断，可能低估 |
| 结果有错 | coding 和写文档的任务强制质检；审查出错不算通过 | Reviewer 也是模型，可能误判 |
| agent 做危险操作 | 权限请求按模式应答并全部记录；工作目录由我们指定 | 默认 `allow_all`；agent 不经请求直接操作时拦不住（取决于 agent 自己的沙箱） |
| 换人导致权限、数据去向变化 | 执行组只允许明确指定的同类型 agent；出错不换人 | — |
| 未授权使用节点 | 配对码（一次性、10 分钟、输错 5 次换码）+ 令牌 | 令牌在节点上以明文保存（文件仅当前用户可读） |
| **局域网窃听** | 默认只在局域网使用 | **通信是明文 HTTP**；跨网络请用 Tailscale 等私有网络 |
| 节点被发现 | — | 局域网里任何人都能看到节点的名称和地址（看不到 agent，也用不了） |
| 提示词注入 | — | 未防护，只在可信环境使用 |
| 未授权访问 AgentNexus | 默认只监听 127.0.0.1 | 没有登录，不要暴露到网络 |

---

### 13.1 本机 HTTP authority 边界

正式主服务与独立 MOM 在最终监听入口统一校验 Host：只允许 localhost、127.0.0.1、[::1]，端口必须匹配实际监听端口（省略端口仅在80允许）。缺失、重复、非法 Host、非白名单域名或 URI authority 不一致时，在所有 handler/静态页面/SSE 前返回403和 E_HTTP_HOST；HTTP 解析器也可能先返回400。转发头不参与准入。HTTP/2 仅在启用该协议的服务中可使用 :authority；当前二进制依赖仅启用 HTTP/1。

不新增远程域名例外或配置；远程/反向代理访问须先给定精确 authority 并另行审定配置，不能以伪造转发头放行。直接使用库路由构造器的自定义嵌入服务须在最终路由上调用 host_guard::protect 并传入 listener.local_addr().port()。该措施不提供调用者身份认证，不能代替准入审批权限。

### 13.2 服务端身份与权限的实施分期

共享契约 [identity-and-approval](contracts/identity-and-approval.md) 的落地方案：范围、分期 S1～S4、对其他线的解锁顺序。

| 项目 | 内容 |
|---|---|
| 状态 | **有效**（2026-12-03 用户批准；S1～S3 已合并。2026-12-05 起重点改为“人与 agent 之间”：S4 拆出最小版 S4a 提前做，排在桌面模式 M0 之前；S1～S3 的多人授权冻结，见 13.2.3 节与 D-93） |
| 来源 | 派工 [Issue #397](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/397) 第 2 项；原为独立文件 `docs/multi-agent-roles-identity-plan.md`，2026-12-05 并入本节 |
| 负责线 | 第 4 线（实现）；消费方：第 3 线 M4（业务写批准带真实操作者）、第 5 线 REQ-03 / 5.4（组织范围） |
| 相关 | [7.8 节](#78-多-agent-分工与协作)（角色协作）；[ai-desktop/DESIGN.md](ai-desktop/DESIGN.md) 第 5、6 节（A7 来源） |

#### 13.2.1 现状盘点（已实现 vs 缺口）

| 契约 | 现状 | 证据 |
|---|---|---|
| A1～A3（批准绑定操作者/参数版本/有效期、展示即批准、幂等一次） | **已实现** | C2 动作网关 `decided_by`、RT-ADAPPR-01～04、RT-WADES-09/10 |
| B2（批准记录批准人/时间/内容摘要） | **已实现** | 同上 |
| B3（同一模型两入口：OpsCase 卡 + Desktop 审批网关） | **已实现** | 决定 60；不合并 API |
| B4（夹具身份标明"测试身份"） | **部分**：桌面 ACL 夹具（alice/bob）经 `x-desktop-principal` 头进入；界面标注未全面覆盖 | desktop_acl.rs |
| A4（能力列表仅发现，服务端重验授权） | 已实现（World Adapter 第 3 节） | WA 设计 |
| A5（会话 agent 只观察/提案，不替代人批准） | 已实现 | WA 设计 |
| A6（生产写入前完成生产身份与角色映射） | 未实现（生产写入未开放，M4 前置） | WA M4 |
| **A7（查询/引用/通知/检索/执行按服务端认证身份与授权范围过滤；撤回后清理缓存与预览）** | **未实现**——现状只有任务证据 ACL 一个点状实例（desktop_acl），无统一身份层 | 本文第 0.3 节「调用者身份认证未做」 |
| B1（人的凭证与 agent 隔离：HttpOnly cookie + Origin；agent 令牌不得作人的批准凭证） | **文档与夹具路径已声明**，实现未做 | 决定 D2 |

#### 13.2.2 范围

**做**：统一服务端身份层（Principal 抽象 + 会话解析 + 授权范围），A7 过滤在桌面读模型与执行入口落地，撤回后缓存/预览清理；B1 按已声明路径实现（浏览器会话凭证）。范围以契约已确认不变量为界。

**不做（明确出界）**：
- 真实登录的排期与选型（SSO/密码存储）——契约「待决定 1」明确本轮不排期，仅在 S4 预留接口位；选型需用户单独拍板。
- 生产身份与角色映射（A6）——生产写入未开放；M3 前再定。
- 组织范围的具体授权模型（第 5 线 REQ-03/5.4 的设计物；本方案只预留 scope 字段）。

#### 13.2.3 分期

| 期 | 内容 | 交付物 | 验收 |
|---|---|---|---|
| **S1 身份层地基** | `Principal { id, kind: fixture|real, display_name }` 服务端抽象；axum 中间件统一解析：真人经浏览器会话（HttpOnly cookie + Origin 校验，B1），夹具头 `x-desktop-principal` 仅在显式开启的测试模式生效（B4 测试身份标注保留）；现有 `principal_or_local` / desktop_acl 的取身份逻辑收敛到该层（行为兼容，测试不放松） | `server/src/identity.rs` + 中间件；RT-IDEN-01（夹具与真人解析）、RT-IDEN-02（生产模式不采信夹具头，落地口径见决定 [2026-12-03-identity-s1-fixture-header-untrusted](decisions/2026-12-03-identity-s1-fixture-header-untrusted.md)） | 既有 ACL/记忆作用域用例全绿（行为兼容） |
| **S2 授权范围与 A7 过滤** | `scopes` 契约化（read/approve/manage + 预留 org_scope 字段）；A7 过滤以一个通用策略入口落地：桌面读模型（会话、记忆、证据、任务）按 principal 过滤——desktop_acl 推广为通用 `authorize(principal, resource) -> Decision`；查询/引用/检索逐面接入。**实施口径（2026-12-03 用户批准）**：分两片——S2a 基建兼容片（`identity::Scope` + `authz::authorize` 入口，证据 get/revoke 接闸，零行为变化，RT-IDEN-03）→ S2b 过滤语义片（任务面归属随会话派生 JOIN `conversations.principal_id`、孤儿任务按 local、未授权读 404 不泄漏、approve 接 approve scope、events SSE 按会话归属过滤，RT-IDEN-10～） | 过滤中间件/查询参数注入；RT-IDEN-03（S2a 判定矩阵）；RT-IDEN-10～（逐面：未授权查询返回空/403/404 而非泄漏内容） | 契约 A7 上半（过滤）逐面用例 |
| **S3 撤回与清理** | 权限撤回（ACL revoke 已有）→ 证据预览与缓存失效：撤回事件挂现有事件总线，读模型侧失效缓存 | RT-IDEN-20（撤回后预览不可访问、缓存条目失效） | 契约 A7 下半（清理） |
| **S4a 人凭证与 agent 隔离（最小版）**（D-93，2026-12-05 排为核心能力，在桌面模式 M0 之前）——**已实现（#742，2026-12-05 用户批准方案后落地）**：批准类接口统一上闸（清单与防漏守卫 `human_session.rs`；含 D-97 的引擎任务批准）、配对码换 HttpOnly + SameSite=Strict 会话 cookie（服务端只存 argon2id 哈希，24 小时滑动过期、重启失效）、Origin 同源校验、登录限速；测试仍可显式开启夹具身份（B4）。已知覆盖的接口逐个列全见 [#742 方案](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/742)；**防** agent 按指令或被提示注入后用普通 HTTP 调批准接口；**不防**能读本机浏览器存储或进程内存的恶意程序（残余风险） | 方案经用户批准（#742 选项卡，2026-12-05）；实现见 [决定 2026-12-05-s4a-human-credential](decisions/2026-12-05-s4a-human-credential.md)；RT-IDAPPR-10～14 | 无凭证或 Origin 不符的调用被拒且状态不变（RT-IDAPPR-10）；浏览器正常流程 E2E 随第 1 线解锁界面联调 |
| **S4 真实登录**（多设备、账号体系；排期待契约「待决定 1」解除后单独立项） | 浏览器登录会话 → 真人 Principal（kind=real）；夹具身份迁移方案届时另定 | 登录端点 + 会话管理；A6 生产身份映射解锁 | 契约待决定 2 届时决策 |

**多人授权冻结**（D-93）：S1～S3 已实现的任务归属、按会话归属过滤、证据 ACL 保持现状，测试照常运行，但不再为多人场景扩展；预留的 `org_scope` 不再推进。单人应用里身份层的作用是区分人和 agent。

#### 13.2.4 对其他线的解锁顺序

1. **S1+S2** → 解锁第 3 线 M4：业务写批准可绑定真实操作者（A6 前半：操作者身份存在），MOM 动作记录的 `decided_by` 从夹具名升级。
2. **S2**（org_scope 字段就位）→ 解锁第 5 线 REQ-03 / 5.4：组织范围读模型有了统一的过滤入口。
3. **S3** → A7 完整生效（通知/检索同样过滤）。
4. **S4**（另行立项）→ A6 生产写入前置完成。

各线在解锁前如需「身份形态」的应用层试验，一律用夹具身份并按 B4 标注「测试身份」，不得自建身份解析。

#### 13.2.5 风险与非目标

- **兼容风险**：现有 `x-desktop-principal` 测试口径被 S1 收敛后，各线在途测试不受影响（测试模式显式开启即兼容）；生产模式默认拒绝夹具头。
- **不做** SSO/密码学选型、组织授权模型设计、生产身份映射（各自出界，见 13.2.2 节）。
- 不合并 Desktop 审批网关与 OpsCase 两入口（B3）。

#### 13.2.6 变更记录

| 日期 | 变化 | 关联 |
|---|---|---|
| 2026-11-27 | 方案稿新建（#397 第 2 交付物，待批准） | #397、identity-and-approval 契约 |
| 2026-12-03 | 用户批准；S1 落地（`identity.rs` + 中间件 + 取身份收敛，RT-IDEN-01/02）；「拒绝夹具头」落地口径定为**不采信**（UI 正常模式也发该头，403 会打断正常使用），见决定 [2026-12-03-identity-s1-fixture-header-untrusted](decisions/2026-12-03-identity-s1-fixture-header-untrusted.md)；依赖夹具头的既有测试显式开启 `test_fixtures`（断言不变） | #397、决定 2026-12-03-identity-s1-fixture-header-untrusted |
| 2026-12-04 | S1 随 PR #564 合并；S2 方案细化经用户批准（两片：S2a 基建兼容 / S2b 过滤语义；任务归属随会话派生、孤儿按 local、未授权读 404 不泄漏、approve 接 approve scope）；会话/历史面已被 #573（REQ-05）按同一口径先行覆盖，S2b 聚焦任务面与事件面 | #397、#564、#573 |
| 2026-12-05 | S2 兼容投影收口提前兑现：#656（#596 U-01）清种子后，ACL 端点 legacy 无头回退 `alice` 使正式环境看不到 local 授权的真实证据（#658）。修复：`acl_principal` Real 身份统一按 `local` 判断（`LEGACY_ACL_DEFAULT` 删除），与单人应用决定一致；RT-IDEN-03 Red→Green、EVSEED-03 授权主体随语义更新。原定 S2 收口项据此关闭 | #397、#656、#658 |
| 2026-12-04 | S2a 随 PR #591 交付（scopes 契约化 + authorize 入口 + 证据接闸，RT-IDEN-03）；S2b 落地（任务面 list/get/cancel/approve/review-verdict/aggregate 随会话派生归属 + events SSE 按会话归属过滤，RT-IDEN-10～14 Red→Green；事件流归属映射订阅时快照、fail-closed） | #397、#591 |
| 2026-12-04 | S2a/S2b 已合并（#591/#601）；S3 落地（撤回信号上事件总线 + `identity.evidence_revoked` 等三个埋点入 DESIGN 10.3「身份与授权」行，RT-IDEN-20：撤回后预览 403/列表消失/总线事件可观测；Red→Green 实录=摘除发事件后事件断言超时失败）。S3 合并后 #397 分期内仅剩 S4（真实登录，契约「待决定 1」解除后另立项） | #397、#591、#601 |
| 2026-12-05 | 并入 DESIGN 第 13.2 节 | 决定 2026-12-05-merge-top-level-designs |
| 2026-12-05 | 重点改为人与 agent 之间：新增 S4a（人凭证与 agent 隔离最小版），排在桌面模式 M0 之前；S1～S3 多人授权冻结 | 决定 2026-12-05-top-level-design-review（D-93） |

---

## 14. 测试

| 层级 | 覆盖内容 |
|---|---|
| core | 状态序列化、中文安全截断；导出 TS 类型 |
| observe | WARN / ERROR 被记录、字段提取、按错误码统计、容量限制 |
| llm | 思考段落清理、**流式过程中的思考段过滤（含标签被拆开）**、从杂乱输出中提取 JSON |
| agents | 计算器、路径越界防护、命令查找、ACP 权限三种模式、预设有效性、节点名转 id、错误码映射 |
| runtime | 提示词：工具清单、默认仓库说明、三种审查模式的规则；执行组：默认选择、类型不一致报错、角色不一致报错、**主力忙时用备份、都忙时排队、释放后接上**、节点刷新不影响执行中的名额；配置：一个或多个成员、角色名写错报错、**不认识的字段被找出来**、模板可解析；地址补全 |
| node | 配对码格式、默认配置 |

端到端测试（假的模型服务 + 真实 HTTP + 模拟 agent）：

| 场景 | 验证点 |
|---|---|
| 基础流程 | 直接回答（两步：判断 + 流式生成；片段推送到界面、思考段被过滤、片段 id 与最终消息一致）、格式错误自动重试、派给 General（写文件 + 质检）、Codex（用 sh 脚本模拟）+ git diff、高风险审批、执行中取消、SSE、路由日志 |
| ACP | 模拟 ACP agent：权限请求、写文件、git diff 证据、结束原因、质检；执行中取消且无残留进程 |
| **出错不换人** | 执行组指定的 agent 握手失败 → 任务失败并带 `E_ACP_HANDSHAKE`；同时存在的其他 agent 没有被使用 |
| **节点** | 未配对请求被拒（`E_NODE_AUTH`）；错误配对码被拒（`E_NODE_PAIR`）；配对成功；任务经节点执行，改动和 git diff 在节点那边；**3 个任务 2 个 agent：两个同时做，第三个排队，两个备份都被用上**；经节点执行的任务取消后名额正确归还；解除配对后报 `E_ROUTE_NO_AGENT`；诊断接口反映执行组状态 |
| 局域网发现 | 节点广播 → AgentNexus 在 1 秒内发现（依赖网络支持组播，默认跳过，需要时手动运行） |
| 评测工具 | 误判分类、审查模式下期望的覆盖规则；在 v2 全部 90 条样本上完整跑通（用假模型，只验证工具本身） |

另外用浏览器手动走过完整流程：自动发现 → 输入配对码 → 经节点执行 → 诊断页。

**还没验证**：真实 llama.cpp 的格式约束兼容性、真实小模型的路由准确率、真实 Codex / opencode / Hermes / pi-acp、多台真实电脑之间的局域网环境。

---

## 15. 已知限制

| # | 限制 | 影响 | 计划 |
|---|---|---|---|
| 1 | 补充要求 = 先路由并通过 Policy，再取消旧任务并重新派发；路由失败保留旧任务 | 成功重派时已完成的部分仍被丢弃；取消与新任务创建尚非原子事务 | 任务拆分后只重做受影响的部分 |
| 2 | ~~任务的背景信息只存在内存里~~ **已解决**：背景信息存在 `tasks` 表，返工时写回（`orchestrator.rs` 的 `get_task_context` / `set_task_context`） | 服务重启后，等待审批的任务批准时仍有背景信息 | — |
| 3 | 服务重启时未完成的任务直接失败 | 不能续跑 | 参考 Temporal / LangGraph 的持久化执行 |
| 4 | ~~因审查进入"待人工"的任务没有"人工判定通过 / 不通过"的入口~~ **已解决**（WP2）：`POST .../review-verdict`；文案「待验收」；见 `docs/fencing/WP2_IMPLEMENTATION_PLAN.md` | — | — |
| 5 | 上下文只取最近的消息 | 长对话会丢早期内容 | 会话摘要 |
| 6 | 发消息时仍要等第一步判断完成 | 判断只输出动作，通常很快；但派活时还要等 Router 分类 | 两步已拆开、回答已流式；Router 可配更小的模型 |
| 7 | 单进程、SQLite | 不能多实例 | Postgres + 消息队列 |
| 8 | 没有登录、没有多用户 | 只能本机使用 | 用户体系 |
| 9 | 节点通信是明文 HTTP，令牌明文保存 | 局域网内可被窃听 | TLS（自签证书 + 配对时校验指纹）、令牌加密 |
| 10 | ACP 没有代理文件和终端操作 | 无法审计 agent 自己做的文件操作 | 实现 ACP 的文件 / 终端能力 |
| 11 | 外部 agent 用它们自己的模型配置 | 不会自动用 `[llm]` 里的本地模型 | 文档说明；以后可通过环境变量传递 |
| 12 | 每个 ACP 任务都新开一个 agent 进程 | 不保留跨任务的 agent 上下文，启动有开销 | 进程池 / 会话复用 |
| 13 | 执行组只按配置分配 | 不能按单个任务指定 agent，也不能多 agent 并行对比 | 按任务指定 / 对比模式 |
| 14 | 节点只执行 ACP agent | 节点上的 Codex 等命令行工具要通过 ACP 适配器接入 | 节点支持 CLI agent |
| 15 | 节点只支持局域网 | 跨互联网需要自己搭私有网络 | 中继服务 |
| 16 | 用户在前一条消息处理完之前不能再发 | 界面限制 | 允许排队发送 |
| 17 | 评测集只评"判断 + 路由"，不评回答质量 | 直接回答、独立审查的质量需要人工看 | 增加"模型当评委"的回答质量评测 |
| 18 | Reviewer 不能读文件 | 文件、仓库的审查交给 general / coding，而不是独立的 Reviewer | 给 Reviewer 只读的文件工具 |
| 19 | Windows 上命令行 agent 没有进程组 | 取消 / 超时只结束直接子进程，孙进程可能残留 | 用 Job Object |

---

## 16. 后续计划

```mermaid
flowchart LR
    P1["第一阶段（当前）<br/>单任务派发<br/>本机 + 局域网节点<br/>执行组 + 质检返工<br/>日志与诊断"] --> P2["第二阶段<br/>任务拆分与并行<br/>背景信息持久化<br/>节点 TLS<br/>MCP 工具<br/>会话摘要"]
    P2 --> P3["第三阶段<br/>评测集 300–500 条<br/>多模型对比<br/>成本估算<br/>（必要时）微调 Router"]
    P3 --> P4["第四阶段<br/>长期记忆<br/>Slack 入口<br/>完整治理体系<br/>持久化执行"]
```

| 想做的事 | 改哪里 |
|---|---|
| 接新的 ACP agent | 配置 `[[acp.agents]]` 三行；常用的加进 `agents/src/acp.rs` 的预设 |
| 让其他电脑的 agent 可用 | 那台电脑运行 `an-node`，界面配对 |
| 接不支持 ACP 的 agent | 实现 `AgentAdapter` 接口并在 `runtime/src/lib.rs` 注册 |
| 加工具 / 接 MCP | 实现 `Tool` 接口并注册到 `ToolRegistry` |
| 改审批 / 质检规则 | `runtime/src/policy.rs` |
| 改执行组的分配规则 | `runtime/src/registry.rs` |
| 加新的错误码 | `core/src/lib.rs` 的 `codes`，并更新本文第 10.4 节 |

---

## 17. 参考来源

- Bryan，《来自工业界的多 Agent 框架最全细节对比》，2025-08-28：https://hustyichi.github.io/2025/08/28/multi-agent/
- OpenAI Agents SDK 多 agent 编排（Handoff 与 Agents as Tools）：https://openai.github.io/openai-agents-js/guides/multi-agent
- Agent Client Protocol：https://agentclientprotocol.com （传输方式：https://agentclientprotocol.com/protocol/transports ）
- ACP 官方 Rust SDK：https://github.com/agentclientprotocol/rust-sdk
- OpenCode ACP：https://opencode.ai/docs/acp
- Hermes Agent ACP：https://hermes-agent.nousresearch.com/docs/user-guide/features/acp
- pi RPC 模式：https://pi.dev/docs/latest/cli-integration ；第三方 pi-acp：https://pi.dev/packages/@geohar/pi-acp
- mdns-sd（纯 Rust 的 mDNS 实现）：https://github.com/keepsimple1/mdns-sd
- tracing-appender（日志文件按天滚动）：https://github.com/tokio-rs/tracing
- AgentNexus 前期设计讨论记录

## 准入接入信息阶段约束（R-20261110-H1）

外部 agent 的 binding 只允许在 Contracted 阶段登记或重登记；进入 Active 后不得通过重复 activate 就地修改 endpoint、角色、agent_type 或 max_concurrent。所有调用入口统一由 AdmissionLedger::set_binding 的状态守卫拒绝，在写记录和 admission.bound 事件前返回阶段错误（HTTP 409）。该修复不提供调用者身份认证或 endpoint 网络白名单；这两类权限/安全策略另待方案确认。

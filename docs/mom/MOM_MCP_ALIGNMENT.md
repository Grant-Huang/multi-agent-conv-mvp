# AgentDeck 与 MOM-MCP 两仓对齐设计

| 项目 | 内容 |
|---|---|
| 状态 | 有效（方向已由项目方确认，见 [决定 2026-12-04-mom-mcp-alignment](../decisions/2026-12-04-mom-mcp-alignment.md)）；2026-12-05 按 MOM 模式目标形态（模拟数据驱动的制造运营桌面）补 MX-11～MX-15、第 4.1 节运行推进、第 4.4 节、S6，并把真实站点（S3～S5）降为后续（[决定 2026-12-05-design-followups-d94-d99](../decisions/2026-12-05-design-followups-d94-d99.md)，D-100～D-104；回应第 7 线讨论单 #745）；各子项按第 6 节分单落地 |
| 总单 | [#677](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/677) |
| 核对基线 | 本仓 `64ecb9a1`；MOM-MCP [`12d445e`](https://github.com/Grant-Huang/MOM-MCP/tree/12d445e6e492447da107fb10986aecc71c2cfc1a) |
| 服务的宪章条款 | 第 3 节第 2 条（工业能力在桌面内、读写世界只经 World Adapter）、CH-P6（业务事实归源系统）、CH-P8（真实与模拟始终可辨）、CH-G4（外部系统只经标准连接器） |
| 负责 | 本文由宪章与设计线维护；两仓各项工作的主责见第 2 节 |

本文只回答“两仓怎么分工、怎么连、按什么顺序准出”。各项契约细节以第 3 节列出的权威位置为准，本文不复述。

## 1. 对齐项与结论

编号沿用 #677 认领留言中的 MX 编号。

| 编号 | 对齐项 | 结论 | 决策 |
|---|---|---|---|
| MX-01 | 两套 DES（本仓 `crates/des` 与 MOM-MCP `mom-des`） | MOM-MCP `mom-des` 为演进方向；本仓 `crates/des` 冻结为 M2 回归基线，不再加新能力。退役另行评审，前提是 MOM-MCP 经 World Adapter 接入并通过同一套 M2 轨迹对比 | D-53 |
| MX-02 | Agent 直接挂业务 MCP、可直接写 | 产品路径只经 World Adapter：读走 Observe，写走“方案 → 案例卡批准 → Execute”。直接挂 MCP 只用于测试与评测配置，正式配置不开写工具 | D-54 |
| MX-03 | “MOM”撞名 | 本仓 **MOM** 指案例、方案、审批与动作记录的权威；MOM-MCP 的 **Mock MES** 是“模拟的源系统”，与真实 MES 一样位于 World Adapter 之后 | D-54 |
| MX-04 | MOM-MCP 浏览器验收台 | 开发与测试工具，不进 AgentDeck 产品导航，不作为用户入口 | D-56 |
| MX-05 | 命名与单人语义 | MOM-MCP 同时支持 AgentNexus 与 AgentDeck：文档和注释统称“AgentNexus 系列（含 AgentDeck）”，代码标识里的 `agentnexus` 不变（用户 2026-12-04 修订，[决定 2026-12-04-agentdeck-name-and-desk-modes](../decisions/2026-12-04-agentdeck-name-and-desk-modes.md) D-63·3）。`tenant_id` 等字段属于已有接口，保留；单人部署时取固定值，不引入多租户语义 | 宪章 v1.7（已有） |
| MX-06 | 契约写在两处 | 按第 3 节一处权威、另一处引用 | D-55 |
| MX-07 | 连接器标准仍是草案 | `mom-external-adapter` 按“业务系统连接器”对待，由第 3 线在 World Adapter 宿主侧接入；[连接器契约](../contracts/connector.md) 获批后按其要求补齐，不在本次改契约 | D-55 |
| MX-08 | 阶段顺序 | 见第 5 节；Odoo 首站审批单另由项目方批准 | D-57 |
| MX-09 | 模拟路径缺串联证据 | 列为阶段 S1 的准出证据（第 5 节） | D-57 |
| MX-10 | 已绑定来源失效 | 两仓已一致：显式报错、不回退模拟。落到同一组契约用例（第 4 节） | 宪章 CH-P8（已有） |
| MX-11 | 产品级端到端准出 | MOM 模式的产品验收就是第 5 节 S1 这条链：DES 推进 → World Adapter 按游标续读事件 → 桌面显示受影响工单（标“模拟”）→ 案例卡批准 → 受信执行 → 在动作账本与来源系统复查；含重连续读、来源不可用显式报错、正式 Agent 工具面不能写。由第 2 线在 #686 签收 | D-100 |
| MX-12 | 业务写入路径 | 只有一条：案例卡批准 → World Adapter Execute → 来源系统（Mock MES 或开源 MES 的 MCP / 适配器）。桌面审批网关不批准业务写入；NexusOps 撤销 | D-101 |
| MX-13 | 开源 MES 的定位 | 由 DES 驱动灌数据的**隔离**开源 MES 实例算“模拟来源”：界面标“模拟”（CH-P8），可写回（写回只经案例卡批准），与真实来源分开配置、授权与取证。接真实工厂的开源 MES 仍按第 4.2 节，降为后续 | D-102 |
| MX-14 | 谁推进模拟时间、怎么推进 | 只有人能控制，Agent 工具面不能推进、调速、重跑、注入故障。两种用法：**实验分析**（速度比 1:1～1:60 或最快，可设停点，不投递事项）与**演示**（先以最快速度预热生成基础数据、不投递事项，再按 1:1～1:60 持续运行、可调速暂停，从演示段起投递事项）；两种都可回放（只读重看、确定性重跑）。细节见 [WORLD_ADAPTER.md 第 4.6 节](WORLD_ADAPTER.md)。2026-12-05 修订：原“首期有界手动推进、自动时钟以后评估”被用户的两种用法取代 | D-103；D-107～D-111（[决定 2026-12-05-sim-run-advance-design](../decisions/2026-12-05-sim-run-advance-design.md)） |
| MX-15 | 首个开源 MES | Odoo 的隔离测试实例（MOM-MCP 已有 Odoo 连接器，可复用）；最小业务链待第 8 线在 S6 方案里核实（“Odoo 制造模块够跑最小链”为推断） | D-104 |
| MX-16 | 工厂模型唯一来源 | 工厂模型（设备、产线、工作中心、班次、物料、BOM、工艺路线、编号规则）只在 MOM-MCP 场景版本里定义；DES 与 Mock MES 同库共用，Odoo 由灌数驱动单向生成；AgentDeck 不另存，绑定记录指纹，每次运行开始前三方比对、不一致不开始。本仓写死的工厂数据降为测试专用 | D-112～D-119（[决定 2026-12-05-factory-model-and-semantics](../decisions/2026-12-05-factory-model-and-semantics.md)） |
| MX-17 | 语义分层与本体 | 本体（内置、版本化，MOM-MCP 编写、第 0 线会签，扩到事件与设备状态）、映射（每来源每版本一份，带标准样本验收）、站点配置（客户现场以后改为数据配置包）三层；显示用语与本体分开；客户特有概念只展示不参与决定 | D-120～D-128 |

## 2. 两仓职责

| 范围 | 主责 | 配合 | 说明 |
|---|---|---|---|
| 产品界面、会话、案例卡、运营频道 | 本仓第 1、3 线 | — | MOM-MCP 不提供产品界面 |
| MOM（案例、方案、审批、动作记录） | 本仓第 3 线 | — | CH-P6 |
| World Adapter 宿主侧：绑定、身份、能力发现、公开响应与错误映射、审批入口 | 本仓第 3 线 | 第 4 线（身份与审批契约） | 权威契约见第 3 节 |
| Mock MES 业务工具、场景与 run、Mock 台账 | 第 7 线（MOM-MCP） | 第 3 线 | 角色是模拟源系统 |
| DES 内核与模型包（演进方向） | 第 7 线 | 第 3 线（本仓 DES 基线与对比） | D-53 |
| 外部连接器（Odoo、OpenMES、Carbon 及今后新增的工业软件适配器）实现与源字段映射 | 第 8 线（2026-12-05 起） | 第 7 线（本体）、第 3 线（宿主接线）、第 5 线（连接器标准） | CH-G4 |
| 工单本体 | 第 7 线 | 第 8 线（映射） | — |
| 两仓串联复跑与准出判定 | 本仓第 2 线 | 第 3、7、8 线 | 问题归属仍归第 2 线 |
| 真实站点部署、凭据、出站 | 项目方批准后由部署方执行 | 第 3、6、7、8 线 | 高风险，逐站审批 |

研发线职责的唯一权威仍是 [INTEGRATION_PLAN.md](../INTEGRATION_PLAN.md)「研发线与近期汇合」；本表只说明本对齐涉及的分工。

## 3. 权威落点（一事一处）

| 约定 | 权威位置 | 另一仓 |
|---|---|---|
| 世界绑定、能力声明（含 `access_mode`）、Observe / Execute 公开数据结构、公开错误码 | 本仓 [WORLD_ADAPTER.md](WORLD_ADAPTER.md) | MOM-MCP 引用，不另写一份；MOM-MCP 的“M3 Observe 候选契约 v1”冻结时迁入本仓该文 |
| 宿主身份、授权、撤权 | 本仓 [DESIGN.md 第 13.2 节](../DESIGN.md#132-服务端身份与权限的实施分期) 与 WORLD_ADAPTER 第 3 节 | 引用 |
| 连接器内部实现、源字段映射、源错误分类 | MOM-MCP [EXTERNAL_ADAPTER_DESIGN](https://github.com/Grant-Huang/MOM-MCP/blob/12d445e6e492447da107fb10986aecc71c2cfc1a/docs/EXTERNAL_ADAPTER_DESIGN.md) | 本仓引用 |
| 工厂模型（场景版本与指纹） | MOM-MCP 场景与主数据（[DESIGN](https://github.com/Grant-Huang/MOM-MCP/blob/8fb5d27/docs/DESIGN.md)“场景输入”“数据与一致性”） | 本仓只记指纹，不另存（MX-16） |
| 工单观测本体（以及后续的事件与设备状态本体；发布须第 0 线会签，MX-17） | MOM-MCP [WORK_ORDER_ONTOLOGY](https://github.com/Grant-Huang/MOM-MCP/blob/12d445e6e492447da107fb10986aecc71c2cfc1a/docs/WORK_ORDER_ONTOLOGY.md) | 本仓引用 |
| Mock MES 业务工具、DES 场景与模型包 | MOM-MCP [DESIGN](https://github.com/Grant-Huang/MOM-MCP/blob/12d445e6e492447da107fb10986aecc71c2cfc1a/docs/DESIGN.md) | 本仓引用 |
| 三源只读验收台账 | MOM-MCP [ADAPTER_READ](https://github.com/Grant-Huang/MOM-MCP/blob/12d445e6e492447da107fb10986aecc71c2cfc1a/docs/acceptance/ADAPTER_READ.md) | 本仓 WA_M3 任务表引用 |
| 首站部署审批 | 本仓 [WA_M3_ODOO_PILOT_REVIEW.md](WA_M3_ODOO_PILOT_REVIEW.md) | 引用 |

跨仓依赖一律按固定提交引用（现做法：本仓按 Git SHA 依赖 `mom-external-adapter`）。升级依赖的 PR 写明新旧 SHA 与对方仓的变更说明。

## 4. 两条调用链

### 4.1 模拟运行（未指定外部系统）

```mermaid
flowchart LR
  U[用户 · AgentDeck 桌面] --> C[会话 / 运营频道]
  C --> M[MOM · 案例与审批]
  M --> W[World Adapter · 模式 des_dynamic]
  W -->|Observe / Execute| X[MOM-MCP 业务 MCP · Mock MES]
  X --> D[mom-des · run 时钟与事件]
  D -->|按游标交付事件| X
```

- 读：Agent 经 World Adapter 的 Observe 读取 Mock MES 投影，结果标注为模拟（CH-P8）。
- 写：Agent 只能提出方案；人在案例卡批准后，由可信服务经 World Adapter 的 Execute 调用 Mock MES 写工具，回执写回 MOM 动作记录。
- 场景注册、时间推进、故障注入、标准答案只在 MOM-MCP 受信控制面，不进 Agent 工具面。
- **运行控制（D-103，2026-12-05 按 D-107～D-111 修订）**：正式配置下由 AgentDeck 宿主经受信运行控制接口推进指定 run，节拍由宿主按速度比控制，MOM-MCP 只提供“推进到第 t 分钟”（幂等）与续读。实验与演示预热在“DES 仿真实验”入口控制，演示段在运营桌面的演示时钟条控制。宿主侧运行控制、事件续读与时间线记录归第 3 线；MOM-MCP 受信推进接口与确定性重跑归第 7 线；故障注入、种子、评测答案仍只在评测控制面。
- **详细设计**：两种用法、接口、状态机、每分钟提交单元与节拍、快过期提醒、回放见 [WORLD_ADAPTER.md 第 4.6 节](WORLD_ADAPTER.md)；界面见 [DES_EXPERIMENT_OPS_SPLIT.md 第 2.1 节](DES_EXPERIMENT_OPS_SPLIT.md) 与 [OPS_DESK.md 第 3.3 节](OPS_DESK.md)。
- **游标约定（D-103）**：宿主先把事件持久记录，再前移本地游标；重连或重试时从已记录的游标续读；事件按事件 id 去重，重复交付不产生重复案例或重复动作。事件游标与业务游标分开记录，验收时一并取证。

### 4.2 真实来源只读（后续，D-102）

本节指接**真实工厂**的来源。由 DES 灌数据的隔离开源 MES 实例不走本节，走第 4.4 节。

```mermaid
flowchart LR
  U[用户 · AgentDeck 桌面] --> C[会话]
  C --> W[World Adapter · 模式 production]
  W -->|身份校验、绑定解析| B[服务端绑定]
  W -->|Observe| A[mom-external-adapter]
  A --> S[(源系统 · Odoo / OpenMES / Carbon)]
```

- 身份或撤权状态无法验证时，在调用来源前拒绝，来源调用数为零。
- 已绑定来源失效时返回可诊断错误（503 / 502），**不回退到模拟**（MX-10）。
- 写入不在本链路，按 M4 另行评审。

### 4.4 开源 MES 模拟来源（D-102、D-104）

```mermaid
flowchart LR
  D[mom-des · run 时钟与事件] -->|受信场景驱动器写入模拟业务数据| O[(隔离的开源 MES 实例 · 首选 Odoo)]
  W[World Adapter · 模拟世界] -->|Observe| A[MES 的 MCP 或 mom-external-adapter]
  A --> O
  W -->|案例卡批准后 Execute| A
```

- 实例必须隔离（专用测试实例、专用凭据），带显式“模拟来源”标识；与已绑定的真实来源分开配置、授权与取证，不共享凭据。
- 数据由 DES 驱动：受信场景驱动器（第 7 线）把 DES 事件转成该 MES 里的业务数据；AgentDeck 只经 World Adapter 读回。
- 写回只经案例卡批准后的 Execute（MX-12）；第 4.3 节用例同样适用。
- 工厂主数据只从 MOM-MCP 场景版本映射写入，不在该 MES 里手工改；灌数后回读核对指纹（MX-16，D-115）。
- DES 管物理世界（设备、时间、产出），该 MES 管业务记录（工单、库存账）；经 Execute 写入的动作必须作为干预同步给 DES，每个虚拟分钟提交时对账一次（D-132）。
- 开工在 S1 签收之后（第 5 节 S6）。

### 4.3 两条链共用的契约用例

1. 未绑定或跨世界引用：403，来源调用为零。
2. 凭据缺失、失效或撤销：401，来源调用为零。
3. 已绑定来源故障：503，且只有该来源收到调用；不出现模拟数据。
4. 响应错配：502。
5. 返回结果带模式标识，界面能区分真实与模拟。

用例编号在第 3 线补录时登记到 `docs/testing/cases/` 与 feature map。

## 5. 阶段与准出

| 阶段 | 内容 | 准出证据 | 回滚边界 |
|---|---|---|---|
| S0 对齐 | 本文与决策合入；第 7 线在 MOM-MCP 改引用、改名，删除重复契约 | 两仓文档互链；MOM-MCP 不再自持 M3 公开契约 | 文档回退 |
| S1 模拟路径串联 | Mock MES 经 World Adapter `des_dynamic` 接入；写只经案例卡批准；演示运行（预热 + 按速度比运行）与按游标续读（MX-14） | 分两项准出（D-143）：**链路打通**用现有 CNC 场景，即下列串联证据；**演示体验**等演示级 CNC 达标后按 [SIM_WORLD_FRAMEWORK](SIM_WORLD_FRAMEWORK.md) 第 6 节验。链路打通的串联证据（MX-09、MX-11）：固定场景与种子（建议 CNC 停机致工单受阻）→ 推进 → 按游标续读事件 → 桌面显示受影响工单与阻塞原因（标“模拟”）→ 读工单 → 提案 → 案例卡批准 → 执行 → 动作账本与 Mock 台账复查；重连后续读不重不漏；来源不可用显式报错；正式配置下 Agent 工具面无 Mock 写工具、不能推进。记录两仓提交、场景版本、业务游标、事件游标 | 停用该世界绑定，退回本仓 DES 基线 |
| S2 DES 对比 | 同一 M2 场景在本仓 DES 与 `mom-des` 上跑轨迹对比 | M2 归一化轨迹一致或差异有说明并获签收 | 保持本仓 DES 为运行基线 |
| S3 Odoo 首站只读 | 按首站审批单执行（需项目方另批） | 审批单“验收顺序”第 1～2 步证据；正式来源计 Odoo 1/3 | 按审批单回退：停用绑定、撤凭据、撤出站 |
| S4 OpenMES、Carbon 单站 | 逐站审批、逐站验收 | 三源 3/3；同一工单读取意图在三源返回可追溯结果 | 逐站停用 |
| S5 写入 | M4 共同评审首个写动作 | 授权、幂等、审计、部分成功、回执查证、恢复契约获批 | 未获批不排期 |
| S6 开源 MES 模拟来源 | 隔离的 Odoo 测试实例，由 DES 驱动灌数据，经 World Adapter 读回、经案例卡写回（第 4.4 节） | 与 S1 同一条链在 Odoo 模拟实例上复跑通过；界面标“模拟”；与真实来源配置隔离 | 停用该模拟世界绑定 |

优先级（2026-12-05，D-100、D-102）：S1 → S6 是主线；S2 可并行；真实站点 S3～S5 降为后续，Odoo 首站审批沿现行流程，不再排在前面。S4 依赖 S3；S5 依赖 S4。本仓 `crates/des` 是否退役在 S2 之后另行评审。

## 6. 拆单计划

模拟世界整体（工厂库、预热快照、演示级场景、Agent 辅助建厂）的工作包 SW-01～SW-14 见 [SIM_WORLD_FRAMEWORK 第 9 节](SIM_WORLD_FRAMEWORK.md)；本节只列 S0～S6 原有拆单。

本文合入后，宪章与设计线逐项开派工 Issue，回链 #677：

| 单 | 主责 | 配合 | 依赖 | 验收 |
|---|---|---|---|---|
| S0 文档改引用、改名、删重复契约 | 第 7 线 | — | 本文合入 | MOM-MCP 文档引用第 3 节权威位置；无 AgentNexus 单称 |
| S1-a World Adapter 接入 Mock MES（`des_dynamic`） | 第 3 线 | 第 7 线 | S0 | 4.3 节用例通过；正式配置不暴露 Mock 写工具 |
| S1-b Mock MES 写工具只经受信 Execute 调用 | 第 7 线 | 第 3 线 | S0 | 正式配置下 Agent 侧 `call_tool` 写入被拒 |
| S1-c 模拟路径串联复跑 | 第 2 线 | 第 3、7 线 | S1-a、S1-b | MX-09 证据 |
| S2 DES 轨迹对比 | 第 3 线 | 第 7 线 | S1-a | M2 轨迹对比报告 |
| S3 Odoo 首站只读 | 第 3 线 | 第 6、7 线 | 项目方批准审批单 | 审批单证据 |
| S1-d 宿主运行控制、事件续读与时间线记录（MX-14） | 第 3 线 | 第 7 线 | S1-a | WORLD_ADAPTER 第 4.6 节：预热、按速度比运行、暂停、回放重看；按游标续读不重不漏；Agent 工具面无控制能力 |
| S1-e MOM-MCP 受信推进接口与确定性重跑（MX-14） | 第 7 线 | 第 3 线 | S0 | 只对宿主开放的“推进到第 t 分钟”（幂等）；确认同场景、同种子、同一组干预能否确定性重跑；评测控制面能力不暴露 |
| S1-f 演示时钟条与实验入口界面 | 第 1 线 | 第 3 线 | 设计已定（OPS_DESK 第 3.3 节、DES_EXPERIMENT_OPS_SPLIT 第 2.1 节） | 按设计实现；E2E 覆盖时钟条显示条件、调速、暂停、快过期提醒、回放页无操作按钮 |
| S6 开源 MES 模拟来源方案 | 第 8 线 | 第 7、3 线 | S1 签收 | 方案给出：Odoo 版本与隔离部署方式、最小业务链、场景驱动器职责、连接方式（MCP 或 mom-external-adapter）；必答：运行中真相与对账、时间语义、多次运行的数据隔离、跨系统身份对照（D-127，#751 留言）；会签 #798 有条件通过，实例放在用户 Mac 上用 Docker 运行、第 6 线部署（[决定 2026-12-05-odoo-sim-source](../decisions/2026-12-05-odoo-sim-source.md)） |

> **说明（2026-12-04）**：本文是用户提供的原始方案 V0.1，按原样保存作为来源材料，不是权威设计。审查结论和采纳范围见 [决定 2026-12-04-generative-ui](../decisions/2026-12-04-generative-ui.md)，权威设计见 [features/generative-ui](../features/generative-ui/README.md)。文中“制枢 AgentNexus”现名 AgentOne；租户、共享、组织模板因单人化不做。

# AgentNexus 生成式工业交互与分析平台
## 设计宪章 · 需求规格 · 技术设计方案

**版本：** V0.1（评审稿）  
**日期：** 2026-12-03  
**适用范围：** 制枢 AgentNexus + MOM，制造运营与精益生产分析、会话式可视化、可持久化工作台  
**状态：** 方案设计，待源码适配验证与技术评审

---

## 0. 执行摘要

本方案提出在 AgentNexus 中建设生成式工业交互能力（暂称 NexusUI），复用 Google A2UI 的声明式 UI 协议与客户端 Renderer，按需引入 AntV 的 AI 可视分析、统计图表和专业图形能力，在此基础上建设制造运营与精益生产 Skill Family，以及会话生成、交互修改、工作台固化和持续运行的完整闭环。

核心不是构建 AI 版绘图软件或另一个低代码看板平台，而是让用户与 Agent 共同设计工作界面，将成熟的分析方法和工作方式沉淀为可持续运行、可授权、可复用的工业应用资产。

**架构决策：** A2UI 管界面表达与运行时渲染；AntV 管专业可视化及可选辅助分析；AgentNexus 管专业语义、技能编排、数据访问、权限、工作台生命周期。普通图表优先验证 GPT-Vis 与 A2UI VegaChart，原则上只保留一个默认引擎；VSM 编辑按需采用 X6。AVA 是可选分析能力，不是生产指标的权威计算来源。

**首个验收闭环：** 用户在会话中比较三条 SMT 产线效率 → 切换 OEE/产量/FPY → 对话修改视图 → 固定到个人工作台 → 重启恢复 → 自动刷新 → 点击 SMT-03 继续分析 → 生成 VSM 并加入同一工作台。所有指标、查询、权限及版本可追溯。

# 第一篇　设计宪章

## 1. 产品愿景与定位

### 1.1 三种互补的产品能力

| 能力 | 定义 | 价值 |
|---|---|---|
| Generative View | 随会话即时生成图表、表格、分析卡、专业图形 | 降低获取信息与分析的操作成本 |
| Generative Workspace | 通过对话与直接操作组合、修改、固化工作台 | 将个性化工作方式转化为持久资产 |
| Industrial Analysis Skill | 基于工业数据和专业方法完成分析、改善建议及验证 | 从生产事实走向持续改善 |

### 1.2 目标用户

生产经理、班组长、精益工程师、质量工程师、设备工程师、运营负责人、实施顾问。面向 SME 的默认体验应强调少配置、快启动、低运维；KA 客户允许扩展专业组件、数据映射与权限策略。

### 1.3 范围边界

本项目不替换 MOM 的交易内核，不建设任意代码执行平台，不把图表生成等同于工业分析，不要求用户为每个图表学习低代码工具。首期仅支持受控只读分析与个人工作台配置变更；真实生产计划、工艺、设备参数的变更走独立业务授权流程。DES 推演、组织模板市场、复杂写操作属于后续扩展。

## 2. 强制设计原则（宪章）

| ID | 原则 | 强制约束 |
|---|---|---|
| C01 | 意图优先 | 文本足够时不生成复杂 UI；图形必须帮助完成当前任务。 |
| C02 | 会话与操作统一 | 自然语言和直接交互修改同一规范化状态；不允许维护两套冲突定义。 |
| C03 | 专业逻辑与展示解耦 | Skill 输出业务结果；Renderer 不推断业务事实、不计算权威指标。 |
| C04 | 确定性优先 | 指标、权限、Schema 校验、数据刷新、布局约束由程序实现。 |
| C05 | 声明式优先 | 模型仅生成白名单组件及受限配置；不允许任意 JS、HTML、SQL 或可执行表达式。 |
| C06 | Pin to Persist | 固化分析语义、数据绑定及 UI 定义，而不是某次 HTML 或模型回复。 |
| C07 | 独立运行 | Query/Event Widget 固化后不依赖 LLM；Analysis Widget 明确其分析任务与预算。 |
| C08 | 上下文连续 | 会话、任务、Surface、Widget、数据版本之间有明确引用，切换空间不丢失工作状态。 |
| C09 | 用户主权 | 用户主动固定的布局和组件不得被 Agent 擅自移动、替换或删除。 |
| C10 | 最小权限 | 数据读取和业务动作必须由服务端重新授权；展示权限不等于执行权限。 |
| C11 | 事实与假设分离 | 数据来源、时间、口径、缺失、估计及模拟状态可见；禁止伪造生产数据。 |
| C12 | 可追溯与可回滚 | 固化、修改、发布、恢复有版本、审计、并发控制和撤销能力。 |
| C13 | 组件与协议可替换 | 内部规范不依赖具体可视化库；A2UI 与 AntV 经适配层接入。 |
| C14 | 私有化友好 | 默认不向第三方绘图 API 或外部分析服务发送客户数据。 |
| C15 | 资产复用 | 知识、Skill、Workflow、Workspace 可独立版本化并协同复用。 |

## 3. 架构决策记录（ADR）

| ADR | 决策 | 理由与代价 |
|---|---|---|
| 01 | 采用 A2UI 作为外部 UI 协议候选，内部保留 Nexus ViewSpec | 降低供应商耦合；需要适配与契约测试。 |
| 02 | Renderer 是平台服务/客户端基础设施，不是 Skill | 避免每个 Agent 重复实现运行时；Skill 负责选择、生成和修改。 |
| 03 | 通用图表优先 POC GPT-Vis，对比 VegaChart | 与 AntV Skill 生态衔接；不同时维护多套默认图表语法。 |
| 04 | X6 用于可编辑工业流程图，G6 用于关系探索，S2 按需 | 专业组件各司其职；按需加载控制复杂度。 |
| 05 | AVA 仅在受控数据边界内辅助分析 | 可复用成熟能力，但不能绕过 MOM 语义和权限。 |
| 06 | Workspace、Widget、Binding 与 Surface 分离 | 持久化定义可独立于会话和 Renderer 版本。 |
| 07 | 沿用现有 AgentNexus 通信、任务与权限设施 | 避免无必要引入第二套 Agent 通信协议；实际可复用性待审查。 |

# 第二篇　需求规格（SRS）

## 4. 用户旅程与典型场景

### UC-01 会话即时图表（P0）

用户询问“比较最近七天三条 SMT 产线效率”。Agent 识别指标、范围、角色，调用已注册 MOM 查询，获得结构化数据、口径和数据时间；选择图表，生成 Surface；用户切换指标或图形类型，系统在已有数据范围内本地响应，不重新调用模型。新增班次维度时重新授权取数。

### UC-02 对话增量修改（P0）

用户要求“增加目标线，突出低于目标的产线，把图改成横向”。系统定位当前 Surface 和组件，生成结构化 patch，校验版本与字段，局部更新，保留焦点、筛选与人工调整状态。目标值来自已授权目标配置或明确的用户输入，并标记来源。

### UC-03 固定与恢复（P0）

点击固定或通过自然语言发起，系统校验当前视图是否可复用，推荐个人工作台与刷新模式。用户确认后原子创建 Widget、Binding 和 Placement，返回保存结果。重新登录后无需模型即可恢复工作台。无法重放的数据源仅允许保存快照（还需满足数据保留政策）。

### UC-04 对话设计工作台（P1）

用户要求“设计生产经理工作台，优先交付风险、设备异常和精益改善机会”。Agent 生成草稿，用户可拖拽、调整、删除、自然语言修改；确认后固化。用户可继续修改已保存工作台，查看差异并撤销。系统不自动覆盖用户固定组件。

### UC-05 动态价值流（P1）

选择产品族、工厂、工艺路线、观察窗口及流转单位，从 MOM 事件重建实际流程，计算排队、加工、WIP、增值时间、Lead Time 等；显示缺失证据与数据质量；VSM 使用专业图元和时间阶梯。点击节点查看工单及异常证据；将动态视图固定到工作台或将历史基线保存为快照。

### UC-06 运营改善闭环（P2）

持续发现等待、库存、不良、过量生产、重复异常；输出改善机会及证据，用户确认后建立 A3/PDCA 任务；调用 DES 做明确假设下的推演（如已有仿真能力），验证改善前后指标及副作用。不能以相关性直接认定根因。

## 5. 功能需求与验收条件

优先级：P0 为首个产品闭环；P1 为制造精益专业化；P2 为持续运营和组织化扩展。

| ID | 优先级 | 需求 | 验收条件 |
|---|---|---|---|
| FR01 | P0 | 识别可视化意图 | 比较、趋势、分布、构成、关系问题匹配合适图形；无必要时返回文字。 |
| FR02 | P0 | 结构化数据结果 | 指标定义、单位、维度、窗口、来源、质量状态均可查询。 |
| FR03 | P0 | A2UI Surface 渲染 | 支持多 Surface、流式安全更新、未知组件降级。 |
| FR04 | P0 | 通用可视化 | 至少支持柱/条/折线、表格、指标卡；单位正确、空值可辨。 |
| FR05 | P0 | 本地交互 | 已取数指标切换、排序、图型切换不调用 LLM。 |
| FR06 | P0 | 对话修改 | 稳定 ID 局部 patch；过期版本拒绝或提示重新合并。 |
| FR07 | P0 | 固化预检 | 验证数据源可重放、字段和权限、刷新能力；提供快照降级。 |
| FR08 | P0 | 一键固定 | 已确认默认策略下原子保存；重复请求不重复创建。 |
| FR09 | P0 | 自定义固定 | 支持已有/新工作台、名称、Live/Snapshot、滚动/固定窗口、刷新、尺寸。 |
| FR10 | P0 | 恢复及运行 | 退出重新登录后无需模型恢复 Query/Snapshot Widget。 |
| FR11 | P0 | 自动刷新 | 受控调度/打开时刷新，失败展示数据时间和错误状态。 |
| FR12 | P0 | 上下文回传 | 点选 SMT-03 后携带实体、指标、数据版本、实际窗口继续对话。 |
| FR13 | P0 | 版本和撤销 | 持久配置修改留版本、可恢复；并发冲突不静默覆盖。 |
| FR14 | P0 | 权限与隔离 | 跨租户、越权数据、伪造 action、权限撤销测试均拒绝。 |
| FR15 | P1 | 对话式工作台设计 | 支持多组件布局、预览、直接操作、发布保存。 |
| FR16 | P1 | 专业 VSM | 真实工艺和事件生成图形，支持专业图元、时间阶梯、证据下钻。 |
| FR17 | P1 | 专业分析 Skill | OEE、瓶颈、等待、WIP、质量、换型等输出结构化结果。 |
| FR18 | P1 | 跨空间呈现 | 会话中生成、专注模式展开、个人桌面固定，共享规范化定义。 |
| FR19 | P2 | Event/Analysis Widget | 可订阅事件或分析任务结果，支持去重、失败、限流与预算。 |
| FR20 | P2 | 角色/组织模板 | 发布、复制、参数化映射、版本迁移、权限重新授权。 |
| FR21 | P2 | 改善闭环 | 建立改善任务、基线、目标、验证窗口和效果证据。 |

## 6. 非功能需求（初始验收目标，须通过 POC 校准）

| ID | 指标 | 建议目标 |
|---|---|---|
| NFR01 | 本地交互 | 典型已加载图表切换 P95 ≤ 150ms，不含网络。 |
| NFR02 | 渲染 | 典型 6 Widget、每图 ≤ 1000 点，数据到达后首次可用 P95 ≤ 1s，指定参考客户端测量。 |
| NFR03 | 恢复 | 典型 6 Widget 工作台定义加载与初始骨架 P95 ≤ 2s，不含慢查询。 |
| NFR04 | 正确性 | 固定指标测试集全部通过；缺失值不按零处理；不合法输入不得进入执行。 |
| NFR05 | 安全 | 越权、跨租户、任意代码执行、外发数据、伪造动作的阻断测试全通过。 |
| NFR06 | 韧性 | 单个 Widget 失败不影响其他组件；缓存过期明确显示；重连可恢复。 |
| NFR07 | 可观测 | UI/查询/刷新/保存均有关联 trace、错误码、耗时及版本。 |
| NFR08 | 兼容 | 组件/Schema 版本可迁移；不兼容时显示错误并允许恢复旧定义。 |
| NFR09 | 易用性 | 支持键盘、可读标签、非颜色单一编码、响应式布局与表格替代。 |
| NFR10 | 部署 | 默认可在客户受控网络运行，依赖和模型外发须单独审批。 |

# 第三篇　技术设计方案（HLD/LLD）

## 7. 总体架构

```mermaid
flowchart TD
  U[用户：会话 / AI桌面 / 专注工作台] <--> R[A2UI Renderer + Nexus Component Catalog]
  U <--> C[C-Agent / UI Planner]
  C --> SK[Generative UI Skill Family]
  C --> AN[制造运营与精益分析 Skill]
  AN --> Q[工业语义查询与指标服务]
  Q --> M[MOM / RelOS / 注册数据适配器]
  AN -.受控辅助分析.-> AVA[AntV AVA]
  AN --> AR[AnalysisResult / Evidence]
  AR --> SK
  SK --> V[ViewSpec 校验与编译]
  V --> R
  R --> AG[Action Gateway]
  AG --> C
  AG --> W[Workspace Service]
  W --> DB[(版本化定义 / 审计)]
  W --> B[Data Binding & Refresh Service]
  B --> Q
  B --> R
  R --> VIS[GPT-Vis 或 VegaChart / X6 / G6 / S2]
```

图为建议逻辑架构，不是现有 AgentNexus 源码结构。C/O/S 的具体调用分工以现有实现为准：C 负责会话与呈现协调，O 负责受控工具及任务调用，S 负责复杂专业分析/结果组织（如果既有定义不同，应适配而非重构）。RelOS 为可选关系与知识支撑，不要求 P0 建设新的本体系统。

### 7.1 关键层次

| 层 | 自研/复用 | 职责 |
|---|---|---|
| Agent/Skill | 自研 + 参考 AntV Skill | 识别意图、分析计划、专业方法、UI 规划 |
| 工业语义与计算 | 自研/复用 MOM | 指标注册、对象映射、证据、确定性计算 |
| ViewSpec 与编译器 | 自研薄层 | 统一组件语义、数据绑定、动作；编译 A2UI 消息 |
| A2UI Runtime | 复用官方 SDK | Surface、组件树、数据模型、事件 |
| Industrial Catalog | 自研适配 | 统一图表、专业图形、业务卡片、主题与交互 |
| 可视化引擎 | 复用 AntV/可选 Vega | 实际图形渲染与编辑 |
| Workspace Service | 自研 | 持久化、布局、生命周期、版本、共享 |
| Data Binding Service | 自研/复用 | 查询注册、刷新、缓存、事件、权限 |
| Action Gateway | 自研/复用 | 校验动作、权限、确认、幂等及审计 |

## 8. 开源选型与集成策略

截至 2026-12-03 查阅公开项目资料：A2UI 官方协议支持组件 Catalog、Surface 与数据模型更新；官方客户端 SDK 支持自定义组件。协议 v1.0 与 v0.9.1 并存，SDK 支持版本不应凭协议版本推断，需锁定实际可用组合。[R1–R5]

| 项目 | 角色 | 推荐处理 |
|---|---|---|
| A2UI | 声明式 UI 协议、SDK、基础 Catalog | 核心引入，保持上游兼容，避免 fork 核心协议 |
| A2UI VegaChart | Vega/Vega-Lite 可视化 Catalog | POC 对照，核查发行与依赖状态，不默认假设已正式发布 |
| GPT-Vis | AI 友好图表渲染 | 通用图表首选候选，经 Nexus Chart 适配 |
| AVA | 辅助数据探索、图表推荐、分析 | 可选服务端 Skill/工具适配；禁止直接访问未授权生产数据 |
| chart-visualization-skills | 图表、G2/G6/X6 等使用指南 | 审查后复用知识和选择策略，不直接安装即放行 |
| X6 | 流程/图形编辑 | P1 VSM 专业图元与交互编辑 |
| G6 | 关系图 | P2 RelOS/质量追溯等图谱场景 |
| S2 | 多维分析表格 | 按真实交叉分析需求引入 |
| Infographic | 解释性信息图 | P2 A3、改善报告等，不作为权威统计图 |
| mcp-server-chart | MCP 生成图表 | 可选导出路径，不是默认动态 Renderer |

特别注意：AntV 的公开 chart-visualization Skill 示例包含远程绘图 HTTP 调用 [R8]。必须删除/禁用默认远程路径，改用本地渲染或企业批准的服务；检查 AVA CLI/SDK 的文件、数据库、网络、模型及遥测行为。禁止直接在生产环境执行未经审查的第三方 Skill 安装命令。

### 8.1 POC 选择门槛

用同一份标准 SMT 数据对比 GPT-Vis 和 VegaChart：图型覆盖、受限配置、React 集成、局部更新、选择事件、导出、主题、离线、体积、性能及许可证。权重建议：功能正确性 25%、安全/离线 25%、交互 20%、维护/版本 15%、性能 10%、导出 5%。任一安全/许可硬门槛失败即淘汰。若 GPT-Vis 当前 API 无法满足必要交互，可选 G2 或 Vega；不同时建设多套普通图表默认实现。

所有开源组件锁定 commit/tag、依赖锁文件、SBOM、许可证及 NOTICE；检查传递依赖、商业分发条件、维护状态和已知漏洞。本文未对具体版本完成许可证法律审计。

## 9. Skill 体系

### 9.1 平台级 UI Skill

首期一个 `generative-ui` Skill，内部按意图路由而非强制拆六个 Agent；后续复杂时再拆分。

| 能力 | 输入 | 输出 |
|---|---|---|
| ui-generate | 用户意图、AnalysisResult、Catalog 能力 | ViewSpec |
| ui-visualize | Dataset schema、分析任务 | ChartSpec/表格或文字 |
| ui-refine | Surface/Widget ID、revision、修改意图 | 受限 patch |
| ui-compose | 工作目标、角色、组件候选 | WorkspaceDraft |
| ui-persist | 目标、当前定义、用户确认 | 调用 prepare/commit 工具 |
| ui-reuse | 已授权模板与适用条件 | 草稿或参数化实例 |

Skill 禁止直接写数据库、直接调用前端任意函数、编造业务数值、伪造用户确认。普通模板可通过规则选择，模型仅在需要理解意图或复杂组合时参与。

### 9.2 制造运营与精益 Skill Family

| Skill | 主要方法与数据 | 结果及组件 | 优先级 |
|---|---|---|---|
| mom-line-performance | 产出、工时、OEE、FPY、班次及产品组合 | 产线对比、趋势、证据 | P0 |
| lean-vsm | 工单/批次事件、路由、WIP、等待、需求 | Current/Future VSM、时间阶梯 | P1 |
| lean-oee-loss | 停机、速度、质量损失 | 损失瀑布、Pareto、下钻 | P1 |
| lean-bottleneck | 节拍、容量、并行资源、阻塞/饥饿 | 山积图、候选瓶颈 | P1 |
| lean-quality | 缺陷、返工、追溯、SPC | Pareto、控制图、根因假设 | P1 |
| lean-smed | 换型事件、作业分类 | 换型分布、内外部作业分析 | P1/P2 |
| lean-opportunity | 跨域损失、重复异常、优先级 | 改善机会卡、证据及置信说明 | P2 |
| lean-pdca | A3、基线、措施、验证窗口 | 改善任务与效果对比 | P2 |
| lean-whatif | 方案假设、仿真配置 | 当前/未来对比、约束与风险 | P2 |

### 9.3 Skill 资产组织（建议）

```text
skills/
  generative-ui/
    SKILL.md
    references/{chart-selection,layout,security,persistence}.md
    templates/
    tests/
  mom-line-performance/
    SKILL.md
    references/metric-semantics.md
    tests/
  lean-vsm/
    SKILL.md
    references/{vsm-method,event-mapping}.md
    templates/
    tests/
platform/nexus-ui/
  contracts/              # Schema 的唯一权威来源
  catalog/                # A2UI Catalog + component metadata
  compiler/               # ViewSpec -> A2UI
  renderer-adapters/      # AntV/Vega/X6 等
  workspace/              # 持久化服务
  bindings/               # 数据绑定、刷新及缓存
  action-gateway/
  conformance-tests/
```

Skill 包引用版本化平台契约，避免复制出多份相互漂移的 Schema。目录是逻辑建议，不要求改变现有仓库组织。

## 10. 工业语义、分析契约和指标治理

MOM 适配层优先复用现有生产对象、状态机、事件和授权接口，按查询注册表连接 ERP、MOM、RelOS 等；不依赖外部系统是否已经定义专用 MCP。生产线、工序、设备、产品、批次/工单、班次等用稳定 ID，显示名仅用于展示。

每项指标注册 metric_id、版本、单位、公式、适用范围、聚合策略、缺失规则、数据来源、时区与生产日规则。OEE = Availability × Performance × Quality；三者须采用一致观察范围及经过确认的定义。汇总时基于有效分子分母重算，不简单平均各产线 OEE。FPY 区分首次通过与最终通过；产量明确良品/总产量及计量单位。

VSM 需区分加工耗时、实际增值时间、等待、转运和必要非增值；WIP 快照不能直接当作队列等待。Little 定律只能在边界及长期稳定性等条件适用时用于估算。并行、返工、批次拆合不得静默摊平成串行流。瓶颈诊断综合负荷、产能、阻塞和饥饿证据。

### 10.1 AnalysisResult 示例（制枢自有契约，模拟数据）

```json
{
  "schemaVersion": "1.0",
  "resultId": "ar-smt-demo-001",
  "skillRef": "mom-line-performance@1.0",
  "mode": "illustrative",
  "datasetRef": "ds-smt-demo-001",
  "queryRef": "mom.line.metrics@1",
  "scope": {"factoryId": "factory-demo", "lineIds": ["SMT-01", "SMT-02", "SMT-03"]},
  "window": {"start": "2026-11-26T00:00:00-08:00", "endExclusive": "2026-12-03T00:00:00-08:00", "timezone": "America/Vancouver"},
  "metrics": [{"id": "oee", "version": "1", "unit": "percent"}],
  "quality": {"status": "illustrative", "missingFields": []},
  "findings": [{"id": "f1", "kind": "observation", "entityRef": "SMT-03", "text": "示例中 OEE 最低，根因未确认", "evidenceRefs": ["ds-smt-demo-001#SMT-03"]}],
  "suggestedViews": ["Chart", "DataTable"]
}
```

示例数据：SMT-01 OEE 82.5%、产量 12500、FPY 98.2%；SMT-02 78.1%、11800、97.6%；SMT-03 72.4%、10600、96.8%。仅用于 POC，不代表真实工厂。

## 11. UI 生成、Catalog 与运行时

### 11.1 内部 ViewSpec（示例，非 A2UI 官方 wire 格式）

```json
{
  "schemaVersion": "1.0",
  "viewId": "view-smt-001",
  "revision": 1,
  "rootId": "chart1",
  "components": [{
    "id": "chart1",
    "type": "Nexus.Chart@1",
    "props": {"chartType": "bar", "categoryField": "lineId", "valueField": "oee", "unit": "percent", "axisMin": 0, "axisMax": 100},
    "dataRef": "ds-smt-demo-001",
    "actions": {"select": "analysis.line.drilldown", "discuss": "conversation.resume"}
  }]
}
```

编译器验证结构、字段类型、引用存在性、循环、组件数量和动作白名单；根据锁定版本生成 A2UI `createSurface`、`updateComponents`、`updateDataModel` 等消息。协议升级通过适配层完成，不将上游 wire 消息直接当作持久化业务对象。实际消息字段、Catalog URI 和版本需由官方 Schema 自动校验。

### 11.2 组件注册契约

每个组件包含 type/version、props schema、data schema、支持的事件与动作、可持久化能力、局部更新能力、可访问性、最大数据量、迁移函数及降级组件。客户端与 Agent 共享经批准的 Catalog；Agent 只接收当前客户端支持的能力子集。

P0：Text、Row/Column、Card、Button、Select、MetricCard、Chart、DataTable、ErrorState。P1：ValueStreamMap、Pareto、Yamazumi、SPC、LossWaterfall、TaskCard；可通过现有 Chart 组合实现的图表不单独重复开发引擎。VSM 专业数据模型应独立于 X6 的节点坐标。

### 11.3 交互状态与更新

Surface ID 唯一标识运行实例；组件 ID 在局部更新中稳定。运行态筛选与选中项区分临时状态和用户主动保存的偏好。自然语言修改必须携带 baseRevision，服务器校验后生成规范化 patch，再同步 Renderer。重连使用最新合法快照及序号恢复，丢失/乱序事件不得回退新状态。会话历史保留当时的证据快照或受控引用；固定的 Live Widget 不反向改写历史消息。

## 12. 工作台持久化模型

```mermaid
erDiagram
  WORKSPACE ||--o{ PLACEMENT : contains
  WIDGET ||--o{ PLACEMENT : placed_as
  WIDGET ||--o{ WIDGET_REVISION : versioned
  DATA_BINDING ||--o{ WIDGET_REVISION : referenced_by
  CONVERSATION ||--o{ SURFACE : hosts
  SURFACE ||--o{ WIDGET_REVISION : originates
  WIDGET ||--o{ SURFACE : instantiated_as
```

关系图为逻辑视图；来源可为空（模板创建等），Widget 仅在明确复用场景共享，P0 默认独立副本。Workspace 与 Widget 版本分开；所有持久对象含 tenant_id、owner、时间、版本、审计引用。

| 对象 | 核心内容 |
|---|---|
| Surface | 运行实例、组件树、数据模型、revision、会话/工作台上下文 |
| Workspace | 名称、所有者、布局、访问策略、版本 |
| Widget | 可复用组件定义、来源、数据绑定、动作与版本 |
| Placement | 工作台中的位置、尺寸、锁定、来源与响应式断点 |
| DataBinding | 查询或事件/分析任务引用、参数、刷新、缓存、数据权限 |
| Snapshot | 不可变数据引用、时间、口径、保留策略、访问控制 |
| WorkspaceRevision | 保存时的完整定义或可重建差异及审计 |

### 12.1 持久化示例（SMT 图表，内部契约）

```json
{
  "schemaVersion": "1.0",
  "workspace": {"id": "ws-production", "tenantId": "tenant-demo", "ownerId": "user-demo", "name": "生产管理工作台", "revision": 8, "visibility": "private", "layout": {"type": "responsive-grid", "columns": 12}},
  "widget": {
    "id": "wdg-smt", "revision": 1, "title": "SMT产线效率对比",
    "component": {"type": "Nexus.Chart@1", "props": {"chartType": "bar", "metric": "oee", "unit": "percent"}},
    "bindingRef": "bind-smt@1", "origin": {"conversationId": "conv-demo", "surfaceId": "surface-demo", "resultId": "ar-smt-demo-001"},
    "actions": ["analysis.line.drilldown", "conversation.resume"]
  },
  "placement": {"widgetId": "wdg-smt", "x": 0, "y": 2, "w": 6, "h": 4, "origin": "user_pinned", "locked": true},
  "binding": {
    "id": "bind-smt", "revision": 1, "mode": "live", "sourceRef": "mom.line.metrics@1",
    "parameters": {"factoryId": "factory-demo", "lineIds": ["SMT-01", "SMT-02", "SMT-03"], "metricIds": ["oee", "output", "fpy"], "window": {"kind": "rolling", "duration": "P7D", "timezone": "America/Vancouver", "boundary": "complete_production_days"}},
    "refresh": {"kind": "interval", "seconds": 300, "onOpen": true},
    "cache": {"ttlSeconds": 300, "maxStaleSeconds": 900},
    "authorization": {"executionIdentity": "current_viewer"}
  }
}
```

生产日边界由工厂配置解析，不等同于自然日；返回实际解析后的时间区间及 dataAsOf。tenantId、ownerId、授权身份由服务端确定，不信任模型填写。保存快照时改为 snapshotRef，不保留无效的自动刷新计划。

### 12.2 生命周期

草稿 → 预检通过 → 用户确认 → 原子保存 → 激活/运行 → 编辑草稿 → 新版本发布 → 归档。失败不改变原版本。删除采用符合数据保留政策的软删除/清理；恢复前重新验证权限、数据源及组件版本。

### 12.3 固定交互

默认按钮“固定”，支持已有工作台、新建工作台、Live/Snapshot、滚动/固定时间、刷新策略及半宽/全宽。已明确默认偏好时可一键固定；新建、共享、覆盖时确认。系统返回真实保存结果，不由模型自行宣称成功。工作台中提供展开、继续对话、编辑、复制、移除与恢复版本操作。固定前展示数据源不可重放或刷新能力不足的限制。

## 13. API 与事件设计

以下为逻辑 Tool 合约，可通过现有 RPC/HTTP/内部工具机制实现。

| Tool | 输入要点 | 输出及约束 |
|---|---|---|
| query.execute | queryRef, parameters | DatasetRef, schema, evidence, actualWindow；服务端授权 |
| ui.create | ViewSpec | surfaceId, revision；Schema 验证 |
| ui.patch | surfaceId, baseRevision, patch | newRevision；冲突返回 409 类错误 |
| workspace.list/get | scope/id | 仅授权对象 |
| workspace.prepare | draft, baseRevision | preview, warnings, confirmationRef |
| widget.prepare_pin | surfaceId, componentId, target, mode | 可固化定义、数据源验证、预览 |
| widget.pin | confirmationRef, idempotencyKey | 原子保存 widget/binding/placement；确认与内容绑定 |
| workspace.commit | confirmationRef, idempotencyKey | 新版本与审计记录 |
| widget.update/remove | id, baseRevision, patch | 权限及锁定策略校验 |
| binding.refresh | widgetId | 新数据版本或错误/陈旧状态 |
| widget.get_context | widgetId, selection, dataVersion | 经授权的实体、窗口、指标、来源 |

确认凭据短期有效、绑定主体/租户/目标/内容摘要/版本，服务端防重放。网络重试使用幂等键及唯一约束。事件建议包含 eventId、tenantId、surfaceId/widgetId、revision、sequence、eventType、traceId、occurredAt；敏感数据最小化，不在日志写入完整工单或密钥。

```mermaid
sequenceDiagram
  participant U as 用户
  participant C as Agent/会话
  participant Q as 查询服务
  participant R as Renderer
  participant W as Workspace Service
  U->>C: 比较三条SMT产线
  C->>Q: 已注册指标查询
  Q-->>C: 数据引用与口径
  C->>R: 经验证的UI描述
  U->>R: 切换指标/固定
  R->>W: prepare_pin
  W-->>U: 预览与刷新策略
  U->>W: 确认
  W->>W: 授权+版本校验+原子保存
  W-->>R: 持久化结果
  R->>Q: 受控刷新（经Binding服务）
  Q-->>R: 最新授权数据
  U->>C: 选择SMT-03继续分析
```

## 14. 数据刷新与持续运行

Query Widget：打开时/周期查询；Event Widget：事件订阅并去重；Analysis Widget：独立 Agent 任务按计划或事件触发，结果发布到 Binding；Snapshot Widget：不可变快照。刷新采用单飞、缓存、退避、限流及可见性策略；默认仅在工作台活跃时刷新普通查询，后台持续分析需明确配置和预算。

缓存键包含租户、授权范围、查询版本、参数、时间窗口，不能跨权限复用。权限撤销立即阻断新请求并清理可见缓存；不得以 stale-if-error 绕过权限。失败展示上次数据时间、陈旧标签及重试入口；超过最大陈旧时限不继续把旧数据当实时数据展示。

Analysis Widget 输出区分事实、假设、建议和人工验证状态；禁止未经授权自动创建生产变更。与现有任务调度、异常治理和 PDCA 机制集成。

## 15. 安全、治理及七层围栏衔接

| 风险 | 控制 |
|---|---|
| 模型生成任意代码 | 受限 Schema、组件和动作注册表；拒绝 eval/脚本/任意 HTML |
| 第三方配置隐藏外部请求 | 禁止任意 URL、外部数据加载、回调函数及不受控 Vega/G2 表达式；CSP/网络隔离 |
| 数据/文档提示注入 | 数据作为不可信输入，工具权限与指令分离，不执行数据中的命令 |
| 越权/跨租户 | 每次查询、下钻、缓存、恢复及模板实例化均服务端授权 |
| 伪造动作 | Action Gateway 校验主体、组件、动作、参数、版本和业务权限 |
| 数据错误 | 指标 Gold set、血缘、时间范围、单位、缺失状态、证据引用 |
| 并发与持久化错误 | 乐观锁、幂等、原子事务、迁移和恢复测试 |
| 资源消耗 | 数据点、组件树深度、消息长度、查询/分析预算及并发上限 |
| 外部依赖供应链 | 版本锁定、SBOM、依赖漏洞与许可证审查、离线验证 |

建议映射到公司现有七层围栏规范，而不是另造一套编号：PR 检查 Schema、单元测试、组件安全和权限；每日检查集成、异常与依赖状态；每周检查指标回归、性能、缓存隔离与端到端流程；里程碑检查威胁模型、工业数据正确性、迁移/恢复和试点客户验收。具体层级名称与责任归属以现有 DEV_STANDARD 为准（未在本次读取）。

## 16. 测试与验收矩阵

| 测试 | 对应需求 | 通过条件 |
|---|---|---|
| T01 SMT 标准数据生成 | FR01–04 | 数值/单位/顺序与 fixture 一致，无虚构事实 |
| T02 图形切换 | FR05 | 指标和图型切换不调用模型；缺失值正确显示 |
| T03 多轮 patch | FR06 | 仅目标组件改变，旧版本拒绝，保留本地状态 |
| T04 固化及幂等 | FR07–09 | 重试仅产生一个 Widget；非法数据绑定拒绝 |
| T05 重启恢复 | FR10 | 清空客户端运行态后重登录恢复定义，无模型调用 |
| T06 刷新及故障 | FR11 | 滚动时间正确，接口失败显示陈旧状态，恢复后更新 |
| T07 下钻 | FR12 | 实体/指标/数据版本/窗口完整，权限重新检查 |
| T08 并发/回滚 | FR13 | 两端编辑无静默覆盖，恢复旧配置成功 |
| T09 安全攻击集 | FR14 | 跨租户、外部 URL、恶意表达式、伪造确认全部阻断 |
| T10 工作台组合 | FR15/18 | 对话和拖拽同源状态，固定组件不被擅自覆盖 |
| T11 VSM Gold set | FR16 | 串行、并行、返工、拆合、缺失事件分别正确处理或明确不支持 |
| T12 工业指标 | FR17 | OEE/FPY/Lead Time 等与独立参考计算一致 |
| T13 事件与分析 | FR19 | 去重、断线补偿、预算、失败与人工验证状态正确 |
| T14 模板 | FR20 | 新组织映射并重新授权，无原租户数据泄漏 |
| T15 改善任务 | FR21 | 假设与实测分离、审批、基线、验证及审计完整 |

测试策略：Schema/编译器单元测试、上游协议契约测试、前端组件测试、浏览器 E2E、指标 Gold set、恶意输入及权限测试、视觉回归、私有化断网测试。LLM 生成结果用固定测试集评估结构合法性、正确组件选择、无凭空数据、合理降级；不能只以“图画出来了”验收。

## 17. 实施路线与阶段门槛

不在未审查代码前承诺固定工期；按门槛交付。

| 阶段 | 交付 | Gate |
|---|---|---|
| G0 技术验证 | A2UI 版本锁定；GPT-Vis/Vega 对照；外发审查；现有 Skill/通信/权限盘点 | 离线渲染、交互事件、许可证与版本可用 |
| G1 会话闭环 | ViewSpec、Catalog、编译器、SMT Skill、基础图表、patch | T01–03 通过 |
| G2 固化闭环 | Workspace、Widget、Binding、快照/动态、刷新、恢复、下钻 | T04–09 通过，P0 发布候选 |
| G3 专业化 | VSM/X6、OEE 损失、质量/瓶颈、工作台组合 | T10–12 通过 |
| G4 运营化 | 持续分析、事件、模板、PDCA、按需 DES | T13–15 通过，真实试点验证 |

### 17.1 研发分工建议

平台架构：契约、协议适配、生命周期与跨模块边界；前端：Renderer、Catalog、布局、交互与可访问性；MOM/领域专家：数据映射、指标、精益方法和 Gold set；Agent 团队：Skill、意图规划、结构化输出及评估；后端：权限、绑定、持久化、调度；质量/安全：独立验收、攻击测试、围栏与发布门槛。产品负责人确认场景、默认策略与用户体验。

## 18. 待决策及风险

1. 核查现有 AgentNexus 前后端技术栈、C/O/S 职责、S1/S2/S3 实际语义、Skill 加载与任务协议；本文仅使用此前讨论中的概念，未检查项目源码。
2. 确认 A2UI 协议/Renderer 版本与发布状态，选定通用图表引擎、接口与许可。AVA 是否进入 P0 取决于收益与安全审查，不是必选依赖。
3. 核查真实 MOM 指标接口、时间戳、WIP 事件、路由与权限；数据不足时先提供有限分析，不能承诺动态 VSM 全覆盖。
4. 确认工作台布局库、数据库、事件总线、缓存和调度是否可复用，避免重复建设。
5. 确认个人工作台的配额、默认刷新、快照保留期、组织发布流程和用户自定义范围。
6. 核查外部模型数据治理、组件许可证与客户部署约束；未进行代码级安全和商业许可审计。

## 19. 公开参考资料

以下资料于 2026-12-03 查阅，用于技术定位；本文自定义的 Nexus 契约不是上游协议示例。

- [R1] A2UI 官方仓库与 SDK：<https://github.com/a2ui-project/a2ui>
- [R2] A2UI Catalog：<https://a2ui.org/concepts/catalogs/>
- [R3] A2UI SDK：<https://a2ui.org/reference/agents/>
- [R4] A2UI 消息协议：<https://a2ui.org/reference/messages/>
- [R5] A2UI 客户端集成：<https://a2ui.org/guides/client-integration/>
- [R6] AntV AVA：<https://github.com/antvis/AVA>
- [R7] AntV GPT-Vis：<https://github.com/antvis/GPT-Vis>
- [R8] AntV chart-visualization-skills（含远程调用示例）：<https://github.com/antvis/chart-visualization-skills/blob/master/skills/chart-visualization/SKILL.md>
- [R9] AVA 可视化与 GPT-Vis 关系：<https://github.com/antvis/AVA/blob/ai/site/content/docs/visualization/overview.mdx>
- [R10] AntV 项目生态：<https://github.com/antvis>
- [R11] AntV X6：<https://github.com/antvis/X6>
- [R12] AntV G6：<https://github.com/antvis/G6>
- [R13] AntV S2：<https://github.com/antvis/S2>
- [R14] AntV MCP chart server：<https://github.com/antvis/mcp-server-chart>

---

**最终原则：AI 生成，程序运行，用户掌控，专业知识持续沉淀。**

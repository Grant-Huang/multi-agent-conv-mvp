# AgentNexus World Adapter 协议设计

| 项目 | 内容 |
|---|---|
| 协议版本 | V1 |
| 状态 | 设计方向已确认，本文按源码修订，协议待实施 |
| 核对基线 | 远端 `master` 的 `6a99206` |
| 首次交付 | 从产品会话经 MOM 进入远程 DES，完成观察、续读、方案选定、人工审批、执行和确认 |

采用完整前端先行，各里程碑用同一前端完成全流程。详见 [实施计划与 Mock 替换](WORLD_ADAPTER_PLAN.md) 和 [Playwright Feature Map](../feature-map/features/world-adapter.md)。

与 MOM-MCP（第 7 线）的分工见 [两仓对齐设计](MOM_MCP_ALIGNMENT.md)：本文是对 AgentDeck 公开的世界契约的权威位置，MOM-MCP 引用本文（[决定 2026-12-04-mom-mcp-alignment](../decisions/2026-12-04-mom-mcp-alignment.md) D-55）。

[DES 实验与运营入口拆分](DES_EXPERIMENT_OPS_SPLIT.md) 定义实验人员和运营人员的产品路径（决定 62）。实验控制经独立入口授权，正式运行的可处置事项由 MOM 发布到 AI 桌面。

与现行计划的关系（2026-11-20）：DES 内核闭环与⑤a 远程工厂基线仍以 [DES_CLOSED_LOOP.md](DES_CLOSED_LOOP.md) 为准；原阶段⑤「车间视图」、WP1 GS1 产品前门与运营桌面 D3 按 DES-31 并入本文 M0～M2；交付硬约束见 DES-32。系统打通总表见 [INTEGRATION_PLAN.md](../INTEGRATION_PLAN.md)，进度入口见 [PLAN.md](../PLAN.md)。

## 1. 目标与架构

World Adapter 让 AgentNexus、审批服务和运营界面通过同一契约访问一个明确的世界。DES 复用现有 MCP 连接器和干预内核。生产侧按站点接入 MES、ERP 和设备数据源，先开放观测，再开放一个可查证的业务写动作。

```mermaid
flowchart TD
    A["AgentNexus · 会话与方案"]
    R["RelOS · 诊断上下文"]
    O["运营桌面与案例卡 · 执行跟踪"]
    M["MOM · 会话绑定、案例和授权"]
    W["World Adapter · Observe / Subscribe / Propose / Execute / Confirm"]
    D["DES Adapter · DesConnector → an-des-mcp"]
    P["Production Adapter · MES / ERP / 设备数据连接器"]
    A --> M
    R --> M
    O --> M
    M --> W
    W --> D
    W --> P
```

MOM 是现有案例、方案修订、审批和动作记录的权威来源。World Adapter 在服务层统一绑定、契约、执行跟踪和错误语义，复用 MOM 的领域校验。MOM 引擎保持同步，MCP 和生产网络调用在服务层进行。RelOS 在当前仓库提供诊断上下文。NexusOps 对应运营跟踪角色，首版复用现有运营入口，审批由 MOM 和案例卡处理。生产身份和角色映射需在开放生产写入前完成。

## 2. 源码校准与实现入口

| 已核对行为 | 实现含义 |
|---|---|
| [`mom_sim.rs`](../../crates/server/src/mom_sim.rs) 在配置连接器时通过 MCP 创建仿真，否则通过进程内入口创建。已有工厂视图、预测、what-if、审核与观测工具路由 | 公共协议叠加在服务层。现代会话入口选定远程世界后，连接不可用时返回错误 |
| [`engine.rs`](../../crates/runtime/src/mom/engine.rs) 的 `approve` 目前只接受夹具身份 `supervisor`，用 MOM 虚拟分钟计算有效期，并绑定案例方案修订与资源版本。 `execute` 先提交案例动作，再调用 `des_after_execute` | 现有审批继续供仿真使用。案例动作已受理与工厂已提交是不同事实。生产必须验证真实身份与动作授权 |
| [`engine_link.rs`](../../crates/runtime/src/mom/des/engine_link.rs) 处理选定或推荐方案。进程内路径直接重推演，远程分支交给 [`remote.rs`](../../crates/runtime/src/mom/des/remote.rs) 产生待发写操作。远程幂等键由案例、方案修订、范围、工具和可选设备组成 | 首版远程执行沿用这条路径。一个 MOM 方案可能产生多条写入，执行记录须跟踪子动作各自回执 |
| [`mom_des_connector.rs`](../../crates/server/src/mom_des_connector.rs) 推进时逐分钟调用 `simulation_advance`、`events_poll`、`equipment_status`，交给 MOM 投递。写入经 MCP 后回写回执，再单独从管理工具同步标准答案 | 工厂发生与 MOM 投递是两个边界。标准答案在工厂内随干预更新，MOM 审核副本存在独立同步窗口 |
| [`mom.rs`](../../crates/server/src/mom.rs) 的现有命令路由在 MOM 命令提交后尝试发送远程写入，出错响应可带 `applied: true` | 此字段表示 MOM 命令已生效，协议只能根据底层业务证据判定工厂动作的结果 |
| [`service.rs`](../../crates/des/src/service.rs) 按 `occurred_at <= now` 冻结已发生事件前缀。维修和调拨调用 `Sim::intervene`，替换之后的事件和标准答案。排产工具只记录计划回执 | 维修、调拨与排产各自声明效果。当前的有序事件前缀可用作 DES 续读来源 |
| 同一文件中工单、干预、事件及幂等映射保存在 `Sim` 内存。连接器只跟踪本实例创建的仿真 | 同一存活实例内可以重放。MCP 子进程重启后，旧世界进入不可用状态。跨重启恢复能力需要独立实现持久化 |
| [`scenario.rs`](../../crates/des/src/scenario.rs) 的 `rerun` 复用场景 seed、选中的 attempt、命名随机流和干预历史。 `Pattern::Script` 也调用模型生成遥测，输入事件锚点固定 | P0 是固定事件锚点且可执行干预的夹具。动态场景另测干预对未来事件的影响 |
| [`main.rs`](../../crates/server/src/main.rs) 在主应用的本地入口创建 scripted MOM，按配置挂运营频道。[`an-mom.rs`](../../crates/server/src/bin/an-mom.rs) 可挂载 DES MCP。[`mom_relos.rs`](../../crates/server/src/mom_relos.rs) 只提供 RelOS 诊断上下文 | 首次交付将现有远程连接器接入承载产品会话的 MOM 实例，并共享案例状态。保留本地夹具的访问范围 |
| [`DECISIONS.md`](../DECISIONS.md) 第 56～58、60 条描述案例卡、运营频道及批准入口 | 会话中的工具、案例卡和运营频道复用现有设计。World Adapter 增加显式世界绑定、协议状态和证据 |

## 3. 世界绑定、身份和能力

MOM 在普通会话选定工厂或从运营入口进入案例时解析服务端绑定。绑定记录包含 `binding_id`、`tenant_id`、会话 ID、`world_id`、`mode`、`scope`、`adapter_id` 和可选后端实例代号。DES 的 `world_id` 指向一轮仿真，内部映射到 `simulation_id` 与工厂实例。生产的 `world_id` 指向注册的站点配置。 `scope` 至少限制车间、产线、对象和操作权限。

调用方提供已认证会话或服务身份。MOM 加载绑定并解析请求中的对象。如果客户端附带 `world_id`，服务端验证它与绑定匹配。提案、游标、执行详情和审批都按同一授权分区查询。切换世界时创建新绑定。运营频道的混合列表可以展示多世界卡片，卡片操作由服务端按案例重新解析绑定后执行。已存在的案例卡仍按案例更新。

在会话绑定结果中返回 `capabilities`：

| 字段 | 用途 |
|---|---|
| `observations`、`event_kinds` | 支持的观测对象和事件 |
| `snapshot_consistency` | `consistent` 或 `per_source` |
| `actions` | 每个动作的类型、参数 schema 版本、目标类型、确认条件和效果 |
| `recovery` | `instance_only` 或 `durable` |
| `mode` | 建议取 `des_dynamic`、`des_fixture` 或 `production` |

能力只用于发现，服务端每次重新验证授权。会话 Agent 可以观察、续读、形成方案以及查询可见执行结果。人工从授权入口作出审批决定，可信服务执行批准动作。MCP 写入、推进、故障注入和标准答案留在内部入口。现有 DES MCP 的 `approval_ref` 是回执关联字段，授权由上游校验。

### 3.1 业务系统接入程度分档（`access_mode`）

依据：[决定 2026-12-04-prototype-review-outcomes](../decisions/2026-12-04-prototype-review-outcomes.md) 第 4 条（D-05，#580）。客户业务系统"接上了多少"用五个白话档位描述，**不再使用 L0～L5 编号**（避免与风险等级 L0～L3、记忆层 L0～L5 第三次撞名，并遵守宪章 CH-U5 不向用户暴露内部编号）。

绑定结果 `capabilities` 增加 `access_mode` 字段，取以下枚举之一；每个接入的源系统单独分档，多源世界取各源档位分别声明：

| 白话（界面显示） | 枚举值 | 什么接上了 |
|---|---|---|
| 无接入 | `none` | 没有任何系统连接，只有人工口述或会话输入 |
| 只有文档 | `docs_only` | 仅有文档、台账等静态资料可检索 |
| 只读查询 | `read_only` | 可按对象查询系统记录，无事件流 |
| 实时事件 | `evented` | 在只读查询之上可订阅事件流（Observe + Subscribe） |
| 可写回 | `writable` | 在实时事件之上可提案并经批准执行（Propose + Execute） |

分档是**能力上限**，逐档向上包含；每一档对系统能力的约束：

| 档位 | 能做 | 不能做 |
|---|---|---|
| 无接入 | 会话内问答、人工补充信息 | 任何自动查询与写入 |
| 只有文档 | 检索文档作为证据来源（证据来源分档见 [MOM 设计](DESIGN.md)） | 查询系统实时记录；作为核验依据 |
| 只读查询 | Observe 按对象读取记录，供方案与取证 | Subscribe；任何写操作 |
| 实时事件 | Observe + Subscribe，事件驱动更新 | 任何写操作 |
| 可写回 | Propose → 人工批准 → Execute → Confirm 全链 | **不设自动执行**：批准与执行网关（M4 门控）不可绕过；影响生产运行的操作（停线、改工艺参数等）永远只提交带证据、风险、回滚方案的变更请求，由授权人在设备系统里执行（D-09，宪章 4.1） |

规则：

- `access_mode` 由服务端在绑定时按站点配置解析，客户端不得声明；调档即重新绑定。
- 界面直接显示白话档名，不显示枚举值；枚举只存在于程序内部字段与配置。
- 未达到 `evented` 的世界不得声明事件游标；未达到 `writable` 的世界 Propose/Execute 一律 `ACCESS_DENIED`。
- `read_only` / `evented` / `writable` 的差异只在写路径与事件流，读取语义一致。
- **与连接器标准的关系**：连接器标准与模型服务接入是第 5 线职责（宪章 CH-G4）；未来 `docs/contracts/connector.md`（连接器契约）创建时须引用本节字段名与枚举，不得另起一套叫法。契约改动仍按约定先出方案、经用户批准。

### 3.2 工厂模型与语义版本（D-112～D-114、D-119～D-124，[决定 2026-12-05-factory-model-and-semantics](../decisions/2026-12-05-factory-model-and-semantics.md)）

模拟世界（`des_dynamic`）的绑定结果额外记录：

| 字段 | 内容 |
|---|---|
| `factory_model` | 场景编号、场景版本、模型包 ID 与版本、设置版本（工作中心、班次）、内容指纹 `scenario_fingerprint`（形态 `factory-v1:sha256:<小写十六进制>`，MOM-MCP 在受信 `open_scenario`／`get_run` 返回；#774 会签）。来源缺指纹时比对场景编号与版本，并记“指纹缺失” |
| `ontology_version` | 所用本体版本（MOM-MCP 本体文档，D-121） |
| `mapping_version` | 每个来源的映射版本（已有，见第 7.1 节） |

- 工厂模型只在 MOM-MCP 场景版本里定义（D-112），本仓不另存一份；桌面显示当前场景版本。
- 观测对象引用了指纹中没有的设备、工作中心等，记为引用不一致错误，不生成事项卡（D-114）；重新绑定时指纹变化，旧运行只读。
- 程序判断用本体概念；桌面显示客户叫法（别名表，D-124）；本体没有的客户概念只展示、只读（D-126）。
- 来源状态无证据映射时保留原值并标 `unmapped`；未映射比例超阈值时桌面提示“语义覆盖不足”（D-122）。

### 3.3 世界列表与看板事项来源（D-163，[决定 2026-12-05-world-list-for-desktop](../decisions/2026-12-05-world-list-for-desktop.md)）

运营看板的“工厂／数据来源”下拉与事项列表，正式模式下只从本节接口读取；前端写死的世界与事项只用于测试与离线预览（D-116、#766）。

**接口**（字段已冻结，会签见 [#799](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/799)，第 3 线在 #792 实现）：

| 接口 | 返回 |
|---|---|
| `GET /api/world/list` | 本部署已配置、调用者有权看到的世界，每项：`world_id`、`label`（客户叫法）、`backend`、`provenance`（`simulated` 或 `production`）、`access_mode`（第 3.1 节）、`factory_model`（第 3.2 节，模拟世界才有）、`run`（当前运行的 `run_id`、`status`、`committed_minute`，没有运行时为空） |
| `GET /api/world/{backend}/cases?world_id=…` | 该世界的事项卡摘要，每项：`case_id`、`world_id`、`title`、`stage`、`owner`、`impact`、`next_step`、`resource_gaps`、`expires_in_minutes`（没有批准时限时为空）；按授权分区过滤，与第 3 节绑定规则一致 |

- 只读；不返回来源地址、凭证、内部实例代号。
- 首期为空的字段（#799）：
  - `run` 只带 `run_id`，`status`、`committed_minute` 为 null；#749 运行控制（第 4.6.3 节）落地后由同一口径填充。
  - `impact`、`next_step` 为 null，`resource_gaps` 为 `[]`：MOM 事项模型还没有这些业务字段，界面显示空态，不从方案或 8D 文本抽词；事项模型扩展后另派单补来源。
- `access_mode` 由服务端按后端声明：mcpmes、mock、des 为 `writable`，prod 为 `read_only`。
- `expires_in_minutes` 取最近期限与批准到期中更早的剩余分钟。
- 列表为空时界面显示“尚未接入世界”的空状态，不回退到写死数据。
- 事项摘要与运行状态的 `pending_approvals`（第 4.6.3 节）用同一 `case_id`；看板以本接口为准，运行状态只用于调速提醒。
- 日志事件沿用 `world.*` 前缀，随实现补登记到 DESIGN 第 10 节。

## 4. 公共契约

V1 先在服务层实现共享 Rust 请求、响应和错误类型。下列 JSON 约定用于类型序列化和契约测试。新 HTTP 或 Agent 工具入口按产品实施阶段接入。已有路由继续按原合同服务原调用方。响应附 `protocol_version: 1`、`request_id` 和 `world_id`。输入 schema 拒绝未知字段。兼容扩展采用可选响应字段。

`object_ref` 为 `{type, id}`。对象和游标在世界内解析。执行和提案 ID 由服务端生成。时间戳用 RFC 3339 UTC。DES 用 `simulation_minute` 表示内核绝对虚拟分钟，另返回 `start_minute`，UI 可据两者显示运行时长。源系统发生时间与服务端接收时间分别记录。客户端将版本和游标视为不透明值。

### 4.1 Observe

请求字段为 `selection`，包含对象类型与可选对象 ID。响应包含 `objects[]`、`as_of`、`cursor` 和 `consistency`。对象包含 `ref`、`source`、`state`、`observed_at` 和可选 `object_version`。只有权威来源能提供可重新校验的版本时才设置该字段。

`consistent` 表示快照与游标在同一发布边界采集。后续公开事件从该游标读取。首版公开流包含订单、报警及登记的执行事件，遥测采样可能随仿真推进变化，客户端通过再次 Observe 刷新这类状态。 `per_source` 返回 `source_watermarks[]`，每个来源记录可续读位置或观测截至时间。只有时间戳的来源标为需要重读，消费者发生断点时重新取该来源快照。多源视图按对象声明权威来源。

### 4.2 Subscribe

请求字段为 `cursor`、`limit`、可选 `wait_ms`。首版用短轮询，`limit` 默认 100，范围 1～1000。首版 `wait_ms` 省略或传 0。响应字段为 `events[]` 和 `next_cursor`。事件包含 `event_id`、`kind`、`subject`、`source`、对应世界时间和经过可见性筛选的 `payload`。

游标绑定租户、世界、流、选择范围及后端实例。读取边界为游标之后，按发布位置升序。只允许跳过不可见事件位置。服务端须先检查选定范围，再按读过的最高位置生成下一游标。空页也返回下一位置。消费者应用事件并保存下一游标。如果两个操作不能在同一事务完成，按 `event_id` 去重。游标过期用 `CURSOR_EXPIRED`，实例失效用 `WORLD_UNAVAILABLE`，跨范围使用用 `ACCESS_DENIED`。游标过期时重新调用 Observe。

### 4.3 Propose

请求字段为 `action_type`、`target`、`parameters` 和可选 `source_event_ids`。服务端验证动作能力、参数和对象映射，返回不可变提案。

| 字段 | 约定 |
|---|---|
| `proposal_id` | 服务端分配，绑定世界与范围 |
| `action_type`、`target`、`parameters` | 经注册 schema 校验及归一化的动作 |
| `preconditions` | 相关对象版本或可重检的业务谓词 |
| `confirmation_policy` | 具体完成条件及所需证据 |
| `action_digest` | 对版本化的规范动作数据计算 SHA-256，覆盖世界、目标、动作、参数、前置条件及确认策略 |
| `expires_at` 或 `expires_at_simulation_minute` | 依世界的审批时钟表示 |

规范摘要由服务端用 RFC 8785 JSON 规范化后计算，编码为 UTF-8。摘要材料包含 `protocol_version` 和动作 schema 版本。审批界面使用服务端保存的提案内容。任何动作内容或前置条件变更都生成新提案，并重新审批。Propose 只登记方案。接入 DES 时将提案与 MOM 案例 ID、选定方案和 `plan_revision` 绑定，选择方案仍经 `select_des_plan`，沿用现有可行性检查和审批失效行为。

### 4.4 Execute

请求字段为 `proposal_id`、`approval_ref` 和 `idempotency_key`。调用方为一次执行意图生成并保存幂等键。返回 `execution_id`、`status`、`confirmation_policy`，以及已知证据或需要等待的阶段。

1. 认证并加载绑定。按 `(tenant_id, world_id, idempotency_key)` 查执行。已有记录且提案与授权标识匹配时返回原执行。键相同但请求不同则报冲突。原记录的读取仍要求调用方有当前访问权限。
2. 对新执行验证当前动作权限、审批有效期、提案摘要、绑定、目标与前置条件。DES 沿用 MOM 的案例修订、资源版本和虚拟时钟。生产授权必须额外绑定实际操作者和职责范围。
3. 在持久事务内登记执行和待处理任务。给幂等范围设唯一约束，同一批准过的提案只允许登记一次。并发竞争时加载已存在记录。已消费的批准以另一幂等键提交时返回 `IDEMPOTENCY_CONFLICT`，供仍有读取权限的调用方找回原执行 ID。
4. 领取任务后在提交边界再次验证前置条件。DES 复用 MOM 校验及连接器的操作顺序。生产支持条件写入时随写入提交对象版本或条件。首次外部提交前若审批已过期且确定未发送，记录拒绝。
5. 首次发送前持久化外部关联键、规范载荷和后端实例代号。收到回执后逐个子动作保存证据，按确认策略汇总状态。网络调用在数据库事务和 MOM 引擎锁外执行。

DES 实现需收敛现有 `Engine::execute` 与 `des_after_execute_remote` 之间的提交窗口。优先让动作登记、待发写和执行引用共享 MOM 的持久提交边界。若现有存储结构要求分两步，则第二步必须能按稳定的案例、方案修订和范围重建，且能区分已排队、已发送、已回执。恢复任务只补缺失步骤。已有命令路由复用同一登记路径，防止老入口与新入口各发送一套动作。

领取待发任务时同时核对案例是否已取消或阻断。尚未发送的子动作停止提交。已经发出的子动作继续保存事实回执，仅更新执行证据，保持案例终态。当前远程派发只按仿真归属筛选，且失败回执可将案例置为 PARTIAL。实现本项时与 [R-20261120-H2](../fix-plans/r-20261120-h2.md) 共用派发与回执守卫。

### 4.5 Confirm

请求字段为 `execution_id`。返回当前状态、状态时间、确认策略、已知证据与子动作列表。重复查询复用同一执行记录。查询可触发权威查证，查证只使用原关联键。执行状态也可发布到订阅流。

DES 执行可包含维修、调拨与排产子动作。写入接受回执证明工单登记或计划已记录。 `order_status` 证明仿真工单随虚拟时钟推进到完成或失败。设备恢复、质量复检等业务条件使用 MOM 的后续观测和既有核验，具体由提案的确认策略指定。

```json
{
  "protocol_version": 1,
  "request_id": "req-521",
  "world_id": "world-des-42",
  "execution_id": "exec-89",
  "status": "applied",
  "confirmation_policy": "maintenance_completed",
  "evidence": [
    {
      "source": "des_mcp",
      "simulation_id": "DES-42",
      "order_id": "example-order-id",
      "status": "accepted",
      "complete_minute": 230
    }
  ]
}
```

### 4.6 运行控制与回放（只用于模拟世界，D-103、D-107～D-111）

本节定义模拟世界（`mode` 为 `des_dynamic`，以及以后由 DES 驱动的开源 MES 模拟来源）的运行控制与回放。真实来源（`production`）不提供本节任何接口，调用返回 `UNSUPPORTED_CAPABILITY`。决策与依据见[决定 2026-12-05-sim-run-advance-design](../decisions/2026-12-05-sim-run-advance-design.md)；界面见 [DES 实验与运营入口拆分](DES_EXPERIMENT_OPS_SPLIT.md) 第 2.1 节（实验入口）与 [OPS_DESK.md](OPS_DESK.md) 第 3.3 节（演示时钟条）。

#### 4.6.1 两种用法

| | 实验分析（`profile=experiment`） | 演示（`profile=demo`） |
|---|---|---|
| 目的 | 快速验证一个设想，收集数据看过程、结果与趋势 | AgentDeck 与 MES MCP 联动演示，人边看边处理事件、做决策 |
| 时间怎么走 | 速度比可调（1:1、1:5、1:15、1:30、1:60、最快），可设“运行到第 T 分钟停” | 先**预热**：以最快速度跑到第 T 分钟，生成基础数据；再**演示段**：按 1:1～1:60 持续运行，运行中可调速、暂停、继续 |
| 往 MOM 投递事项 | 不投递（与“试跑”一致，投递计数为零） | 预热段不投递，只写进来源系统作为历史与基础数据（D-109）；演示段开始那一刻起才投递 |
| 从哪里控制 | “DES 仿真实验”入口 | 预热在实验入口发起；演示段在运营桌面的演示时钟条（D-107） |
| 回放 | 要（4.6.6） | 要（4.6.6），含桌面一侧（D-111） |

速度比 `1:N` 指现实 1 分钟对应仿真 N 分钟（D-108）。1:60 即现实每秒推进 1 个虚拟分钟（现有 MOM 时钟的节拍）；1:1 即现实每分钟推进 1 个虚拟分钟。“最快”表示不等墙钟，只用于实验与预热。

#### 4.6.2 谁能控制

- 只有人能控制：接口只接受人的浏览器会话凭证（DESIGN 第 13.2 节 S4a），或宿主内部调用（测试夹具、复跑脚本经显式开启的夹具身份）。
- Agent 工具面没有预热、运行、调速、暂停、重跑、改种子、注入故障的能力；Agent 只能在回答里建议，由人决定。
- 场景、种子、故障注入、标准答案仍只在评测控制面（第 7 线）。

#### 4.6.3 接口

| 方法与路径 | 用途 |
|---|---|
| `GET /api/world/{backend}/run?world_id=…` | 读运行状态 |
| `POST /api/world/{backend}/run/warmup` | 演示预热：最快速度跑到 `until_minute`，不往 MOM 投递 |
| `POST /api/world/{backend}/run/play` | 按速度比持续运行；运行中再次调用即调速 |
| `POST /api/world/{backend}/run/pause` | 暂停（当前这一分钟提交完后生效） |
| `GET /api/world/{backend}/runs/{run_id}/timeline?from_minute&to_minute&kinds` | 回放：只读读取已记录的时间线 |
| `POST /api/world/{backend}/runs/{run_id}/rerun` | 确定性重跑：同场景、同种子、同一组已执行的人工决策，生成新运行 |

公共请求字段：`world_id`、`expected_minute`（发起时看到的已提交虚拟分钟，不一致返回 `PRECONDITION_FAILED`，防两个窗口互相覆盖）、`request_id`（幂等键；同键异载荷返回 `IDEMPOTENCY_CONFLICT`）。

| 接口 | 其他字段 |
|---|---|
| `warmup` | `until_minute`（不超过场景终点；只能在演示运行、且尚未开始演示段时调用） |
| `play` | `ratio`：`1`、`5`、`15`、`30`、`60`，实验另可取 `max`；`until_minute`（可空，实验用：到点自动暂停）。演示运行第一次 `play` 即开始演示段，记下 `delivery_from_minute` |
| `rerun` | `from`：首期只支持 `start`（从头）；`apply_recorded_decisions`：默认 `true` |

运行状态字段：`world_id`、`run_id`、`profile`、`provenance`（固定 `simulated`）、`phase`（`setup`、`warmup`、`live`）、`status`、`ratio`、`start_minute`、`committed_minute`、`horizon_minute`、`until_minute`、`delivery_from_minute`（演示段起点；之前的事件不投递）、`stop_reason`、`last_error`、`pending_approvals`（全部待批准卡）、`expiring_approvals`（4.6.5a）、`rerun_of`（重跑来源运行，可空）。两个待批准卡列表每项为 `case_id`、`title`、`expires_in_minutes`（剩余虚拟分钟）。所有 `*_minute` 字段都是内核绝对虚拟分钟，第 0 分钟 = 第 1 天 00:00；界面直接把 `committed_minute` 换算成“第 N 天 HH:MM”（[SIM_WORLD_FRAMEWORK.md](SIM_WORLD_FRAMEWORK.md) 第 5 节 C-01、C-10；回答 #757）。

#### 4.6.4 状态机

| 状态 | 含义 |
|---|---|
| `idle` | 已建立运行，未在走 |
| `warming` | 演示预热中（最快速度，不投递） |
| `playing` | 按速度比运行中 |
| `paused` | 暂停 |
| `finished` | 到达场景终点 |
| `error` | 来源出错已停止；不回退到旧数据或别的模拟（MX-10） |

- 演示：`idle →(warmup) warming →(到 until_minute) idle →(play) playing ⇄(pause/play) paused → finished`。预热可跳过（直接 `play` 即从当前分钟开始演示段）。
- 实验：`idle →(play) playing ⇄ paused → finished`；`until_minute` 到点转 `paused`。
- `stop_reason`：`until_reached`、`user_paused`、`horizon_reached`、`source_error`、`host_restart`、`model_mismatch`。
- 预热中可以 `pause`（停在已提交分钟，再 `warmup` 继续）。
- 宿主重启：`warming`、`playing` 一律转为 `paused`，`stop_reason=host_restart`，不自动继续。
- 同一世界同时只有一个控制者生效：靠 `expected_minute` 与 `request_id` 判定。
- 运行前对齐工厂模型（D-119）：从 `idle` 进入 `warming` 或 `playing` 前，比对 DES 与 Mock MES 一方、来源系统（如 Odoo，S6）、本绑定记录的工厂模型指纹（第 3.2 节）；不一致则停在 `idle`，返回差异清单，`stop_reason=model_mismatch`。实验运行同样检查。

#### 4.6.5 每一分钟的提交单元与节拍

运行按虚拟分钟逐个提交，每一分钟是一个不可分割的单元：

1. 目标分钟 `t = committed_minute + 1`。调用来源的**按绝对分钟推进** `advance_to(run_id, t)`，幂等键 `run_id:t`；来源已到达 `t` 时直接返回成功（第 7 线 #750）。
2. 从已提交的事件游标续读事件，直到空页（第 4.2 节）。
3. 在宿主的一个持久事务里：按 `event_id` 去重**记录**事件（回放的来源，4.6.6）；`t ≥ delivery_from_minute` 且为演示运行时交给 MOM 投递，否则只记录；写入新的 `committed_minute` 与事件游标。事件游标与 MOM 投递位置分开存放（第 6.1 节）。
4. 事务提交后才发布快照与公开水位（第 6.1 节）；界面只显示已提交的分钟。
5. 第 1～3 步任何一步失败：本分钟不提交，状态转 `error`；再次 `play`/`warmup` 从同一 `t` 重试，靠幂等与去重不重不漏。

节拍：速度比 `1:N` 时，相邻两分钟提交的墙钟间隔为 `60/N` 秒（1:60 为 1 秒，1:1 为 60 秒）；上一分钟提交耗时超过间隔时不补跑、不累积，界面显示“跟不上设定速度”。`max` 与预热不等墙钟，每提交 10 分钟检查一次暂停请求。暂停与调速在当前分钟提交后生效。

- 运行与执行共用宿主现有的串行锁（`crates/server/src/mom_des_connector.rs` 的 `ops` 锁）；人批准后的执行发生在当前已提交分钟。
- 每次调用来源的超时沿用连接器现有的 30 秒；超时按失败处理（第 5 步）。

#### 4.6.5a 待批准卡快过期时（演示段）

批准卡有效期按虚拟分钟计算（`crates/runtime/src/mom/engine.rs` 的 `approval_ttl_minutes`）。演示段持续运行，所以不拦截推进，改为**提前提醒**：

- 按当前速度比，某张待批准卡离过期不足现实 60 秒时，`expiring_approvals` 列出它；演示时钟条与该事项行同时提醒，并给“暂停”按钮。
- 不自动暂停（人可能有意让它过期）；卡按契约 B7 正常过期，过期后批准返回 409 `APPROVAL_INVALID`。
- 调高速度比时，若会让某张卡在现实 60 秒内过期，调速前先让人确认：界面按运行状态的 `pending_approvals` 与目标速度比计算（剩余现实秒数 = `expires_in_minutes × 60 / ratio`），服务端不拦截（#757 第 2 问选方案 A）。

#### 4.6.6 回放（D-110、D-111）

两种回放都只读，界面整页标“回放”，不出现任何批准、执行、推进按钮。

1. **重看**（`timeline`）：读 4.6.5 第 3 步记录下的事件，加上 MOM 动作记录里的事项、方案修订、批准人与批准时间、执行与回执，按虚拟时间排成一条时间线；可拖动、可按 1:1～1:60 或最快播放。演示运行的时间线标出预热段与演示段的分界。
   - 首期不包括会话里 AI 的原话，只包括事项与会话的引用（助手建议，用户可改）。
   - 实验运行的时间线同时提供趋势数据，供实验入口画趋势图。字段（2026-12-07 冻结，[决定 2026-12-07-trend-series-fields](../decisions/2026-12-07-trend-series-fields.md)）：
     - `timeline` 响应带 `trend.series[]`，每项 `{ key, label, unit, points }`；`points` 为 `[[绝对虚拟分钟, 数值], …]`，每个已提交分钟一个点，与快照水位同一分钟边界（SIM_SCENARIOS 第 7 节）。
     - 首批 `key`：`equipment_state:<设备 id>`（数值为状态码，状态码表随响应在 `trend.state_codes` 给出）、`wip`（在制数量）、`good_output_cum`（累计合格产出）、`overdue_orders`（超期未完工单数）。`label` 为中文名，`unit` 为单位文字（状态码序列为空字符串）。
     - 新增指标（设备健康、各车间特有指标）按同一形状追加新的 `key`，不改已有 `key` 的含义；追加时第 3 线开会签小单给第 0 线。
     - 读不到或形状不符时，前端不画图、不报错（[决定 2026-12-05-exp-run-view-trend-shape](../decisions/2026-12-05-exp-run-view-trend-shape.md)）。
   - 时间线头部记录本次运行用到的全部版本：场景与工厂模型指纹、模型包、设置、本体、各来源映射版本，回放按当时版本解释（D-128）。
   - 实验结果标出 DES 参数来源（示例值、历史数据拟合、专家估计）；未校准时提示“参数未校准”（D-129）。
2. **重跑**（`rerun`）：同场景、同种子，把原运行中**已执行**的人工决策按原虚拟分钟重新施加，生成新的 `run_id`（`rerun_of` 指向原运行），结果应与原运行一致；改某个决策再跑属于新实验，首期不做“从中途分叉”。重跑一律按实验运行处理，不往 MOM 投递。
   - 前提：MOM-MCP 的 DES 能确定性重跑（第 7 线 #750 确认）；不能时本项推迟，只做重看。

记录保留：运行结束后时间线保留，直到人删除该运行（删除属“先停下来问人”的数据删除，界面二次确认）。

#### 4.6.7 日志与审计

按 DESIGN 第 10 节记录 `world.run.warmup`、`world.run.play`（含调速：`ratio`、`until_minute`）、`world.run.pause`、`world.run.stopped`（`to_minute`、`stop_reason`、出错时 `code`）、`world.run.rerun`（`rerun_of`）；都带 `world_id`、`run_id`、`profile`、发起人、`from_minute`；`world.run.warmup`、`world.run.play` 另带工厂模型指纹与对齐结果（D-119）。每分钟提交不单独记日志，出错时记一条。

#### 4.6.8 用例草案（第 3 线登记编号，先 Red 后 Green）

1. 实验：`play` 速度比 1:60 与 `max`，`until_minute` 到点暂停；MOM 投递计数为零。
2. 演示预热：最快跑到 T；预热段事件已记录、MOM 投递计数为零、来源系统里有对应数据。
3. 演示段：`play` 后 `delivery_from_minute = T`，此后的事件生成事项；1:1 时两次提交间隔约 60 秒（用可控时钟测）。
4. 运行中调速、暂停、继续；暂停在当前分钟提交后生效。
5. Agent 工具面调用任何运行控制被拒，状态不变；无人凭证或 Origin 不符被拒（随 S4a）。
6. 第 2 步续读失败后重试：事件不重不漏、事项不重复。
7. 宿主在运行中重启：恢复为 `paused`、`host_restart`，已提交分钟与游标不丢。
8. 演示段卡快过期：提醒出现、不自动暂停；调高速度会使卡过期时先确认。
9. 回放重看：时间线含事件与桌面侧记录，界面无任何操作按钮；预热与演示分界可见。
10. 重跑：结果与原运行一致（待 #750 确认确定性后启用）。
11. 来源不可用：`error`，界面显示错误、不把旧数据当最新。
12. 真实来源世界调用任一接口：`UNSUPPORTED_CAPABILITY`。

#### 4.6.9 预热快照、接着跑与重置（D-133～D-136，[决定 2026-12-05-factory-model-and-semantics](../decisions/2026-12-05-factory-model-and-semantics.md)）

- **两层数据**：基础数据（工厂模型与主数据，带版本）重置不动；预热数据与运行数据属于某次运行，可重置。
- **预热快照**：预热到 `until_minute` 后自动保存，记录 `snapshot_id`、场景指纹、种子、预热时长；包含来源系统的业务数据与 DES 自身状态（待发生事件队列、各随机流位置、已提交游标）。同种子同时长生成的快照内容相同。
- **复用与接着跑**：从快照开新运行（`rerun_of` 之外新增 `from_snapshot`），可继续预热或直接开始演示段；原快照不变，可再次使用。
- **两档重置**：回到预热快照（快）；回到基础数据（之后重新预热，可换种子或时长）。复用、接着跑和两档重置都**创建新运行**，宿主把绑定切到新运行，新运行处于 `idle`；原运行的时间线保留，旧批准与重试回执归原运行，新运行不继承（#774 会签）。
- **谁能做**：只有人，在“DES 仿真实验”入口发起，界面二次确认；Agent 工具面没有重置。被重置运行的时间线默认保留；删除属“先停下来问人”的数据删除。
- **候选接口**（字段名待第 7 线答 #750、#753 后定稿）：`POST /api/world/{backend}/run/reset`（`to`：`warmup_snapshot` 或 `base_data`）、`POST /api/world/{backend}/run/from_snapshot`（`snapshot_id`）；公共字段同第 4.6.3 节。日志事件 `world.run.reset`、`world.run.from_snapshot`（DESIGN 第 10 节，随实现补登记）。

## 5. 状态机与错误

| 状态 | 定义 |
|---|---|
| `accepted` | MOM 或协议执行记录已受理，权威写入结果待取得 |
| `applied` | 要求的业务写入已有提交证据，完成条件可能仍待满足 |
| `confirmed` | 动作登记时约定的完成条件已有权威证据 |
| `rejected` | 审批、权限、前置条件或能力未通过，确定没有业务副作用 |
| `failed` | 取得明确失败证据。返回失败子动作和已知成功的子动作 |
| `unknown` | 尚无法判定外部写入或完成结果，保留上次已知阶段、原关联键和恢复原因 |

正常状态顺序为 `accepted → applied → confirmed`。同一份证据满足多个阶段时可以一次推进。等待结果期间可进入 `unknown`，取得证据后恢复到相应已知状态。子动作存在明确失败且其余结果已知时，返回 `failed` 和部分成功证据，同步保留 MOM 的 `PARTIAL` 与 `CompensationRequired`。仍有影响整体结论的未知结果时，保持 `unknown` 并返回已知失败信息。运行独立对账时使用带版本的状态更新，防止晚到的较旧回执覆盖新证据。

错误响应至少包含 `code`、`message`、`request_id` 和可选的可公开详情。

| 错误 | 处理 |
|---|---|
| `INVALID_ARGUMENT`、`ACCESS_DENIED`、`UNSUPPORTED_CAPABILITY` | 修正请求或使用已授权的操作 |
| `CURSOR_EXPIRED` | 同范围重新 Observe |
| `WORLD_UNAVAILABLE` | 检查世界实例。DES 工厂重启后旧运行保持不可用，已登记执行仍可查历史 |
| `APPROVAL_INVALID`、`PRECONDITION_FAILED` | 重新观察、提出方案并审批 |
| `IDEMPOTENCY_CONFLICT` | 检查原请求及已保存的键 |
| `BACKEND_UNAVAILABLE` | 仅在确定本次调用未发送或未受理时提示安全重试 |

客户端调用超时后用原键重试。适配器写入超时后使用原关联键查证，或者在权威后端提供可靠同键去重时重发同载荷。在权威后端缺少可靠去重时，须有权威证据确认原请求无副作用，才允许按动作恢复策略再次提交。单次查询无结果、源系统同步滞后和后端失联应进入 `unknown`。

## 6. 远程 DES 落地步骤

### 6.1 产品前门与公开事件边界

主应用进程内的 MOM 和独立运行的 `an-mom` 目前各自构造服务状态。首版建议在现有主应用 MOM 启动路径复用 `with_des` 和 `DesConnector`，由工厂入口、案例、运营发布器和适配器共用同一个 MOM 引擎。远程运行的推进走 `DesConnector::tick`。同一个运行由一个连接器实例管理。维持现有本地夹具限制，生产部署需另行接通实际身份认证。

首版采用**经 MOM 正式投递的世界观测事件**，产品视图以同一 MOM 视图和公开事件位置为准。MCP `events_poll` 的数字位置只供连接器搬运厂内已发生事件。MOM 写入的 `DesPlanApplied` 等案例事件可以另行映射为执行进展，其业务含义由回执与状态转换确定。

`DesConnector::tick` 当前先推进工厂并取得批次，再依次调用 `des_ingest_remote` 与 `Engine::advance`。实施时在 MOM 完成该分钟交付后才发布新的快照和公开水位。可在现有持久更新单元内记录投递位置和快照引用，或以已提交的发布批次作为唯一读边界。取数、入队或投递中断时继续服务最近一次完整边界。重试时按事件 ID 重用已入队记录。验收覆盖快照发布前中断后续读。工厂和 MOM 两种游标分别存放。

### 6.2 复用远程写入并补齐恢复

远程写入复用现有映射：

| MOM 动作 | MCP 工具 | 权威证据 |
|---|---|---|
| `eam.maintenance` | `maintenance_order_create` | 设备、工单 ID、开始和完成分钟 |
| `mro.transfer` | `tooling_transfer_create` | 目标设备、调拨单号、到达分钟或失败原因 |
| `mes.reschedule` | `production_schedule_apply` | 计划标识和记录回执，效果为登记 |

沿用连接器的异步操作锁与 10 秒握手、30 秒工具调用超时。请求取消后的结果由持久任务查证。MCP 子进程随连接器释放清理。

同一工厂实例内保留现有子动作幂等键，并将它与 World Adapter 执行 ID 持久关联。写入成功、回执丢失时，在工厂实例仍存活的情况下按原键重试获取原回执。回执批次中途失败时恢复每个子动作的状态。受理和权威回执之间的步骤都可重试。工厂实例发生变化时停止对旧运行的提交，以保存的证据决定能否确认，其余进入待查证状态。

`Sim::intervene` 冻结截至当前仿真分钟的前缀，重推演时只替换其后的事件。MOM 进程内分支同样保留已投递事件及当前分钟到期的待投递记录。新契约在同分钟以现有边界为准。若要对外公开 `world_revision`，需先在权威内核增加修订号，在干预、未来事件、标准答案和回执中以同一个修订标识发布。CASE 的 `plan_revision` 继续表示业务方案版本。修订能力就绪前，权威工单和虚拟时刻足以支持首版执行确认。

### 6.3 审核答案

工厂内部通过 `Sim::intervene` 同步更新事件和答案。MOM 在派发并记录回执后调用管理接口刷新其答案副本。基线中回执入账就清除相应待发记录，因此刷新失败后单靠重新派发无法保证补齐答案。实施时给审核侧记录待同步状态，支持独立补偿重试。审核只用与当前已知干预一致的副本。管理调用保留内部凭据。普通会话的 Observe、Subscribe 和 Confirm 只序列化授权可见的字段。

### 6.4 正常路径示例

1. 会话选择 Line B 的远程 DES 运行，MOM 加载世界绑定。
2. Agent 读设备快照，从返回游标收到正式投递的 Cpk 或振动事件。
3. MOM 更新现有案例和方案。用户经既有方案选择能力选择可行方案，在运营频道的 `OpsCase` 卡审批当前修订。
4. 执行入口归档提案与授权，调用 MOM 现有执行路径，发出维修、调拨和排产子操作。
5. 工厂接受维修干预并重推演，同时保留已发生事件。连接器写回回执。
6. Agent 用执行 ID 查询状态。若确认条件要求维修完成，则推进虚拟时钟后查询工单。若还要求复检，通过 MOM 后续观测取得证据。
7. 运营桌面显示同一案例、执行 ID、已知回执和未完成阶段。

## 7. 生产适配器

每个站点配置对象映射、字段权威来源、接入方式、凭据引用、时钟和事件水位。工单由站点配置的 MES 或维修系统提供，库存过账由 ERP 或指定库存系统提供，设备状态与报警来自工业网关、历史库或 MES。先交付观测和续读，每条结果保留来源及截至时间。

首个写动作建议为 `create_maintenance_order`。站点需提供实际审批身份、可靠的业务关联号，以及按该号查证的能力。输入包含设备、故障引用、优先级和维修摘要。业务关联号由 `execution_id` 生成并在首次发送前保存。执行时在权威系统校验目标和站点约束。确认时用原业务号查询工单，核对站点、设备和动作，保存工单编号和状态。动作的完成条件是核实工单创建。设备恢复通过独立的维护阶段确认。PLC 作为设备观测来源，现场联锁与控制由现有系统负责。

站点缺少安全的并发条件或超时查证能力时，能力声明只开放已验证的操作。人工对账使用原关联号，记录操作者、来源、证据和状态转换。

### 7.1 生产工单只读切片与来源语义（D-55，S0 字段清单归并）

依据：[决定 2026-12-04-mom-mcp-alignment](../decisions/2026-12-04-mom-mcp-alignment.md) D-55；字段候选清单来自 MOM-MCP（#682 S0 交付，MOM-MCP PR #208/#210 已合并）。适用于生产只读链（§4.2）与经 `des_dynamic` 接入的 Mock MES 模拟世界（§4.1）共同的工单投影语义。

**只读工单形状**：公共契约的 `selection` 与 `objects[].ref`/`objects[].state` 不变。生产工单只读切片用不透明 `work_order` 引用选择唯一对象（引用结构由来源适配器解析，客户端视为不透明值）。`state` 携带：`display_number`（人读编号）、`source_status`（来源原始状态）、可空 `normalized_status`（归一状态；无法归一时为 null）、`mapping_version`（归一映射版本）、可选 `mapping_issue`（映射存疑说明）、`source_updated_at`（来源侧更新时间，与 `observed_at` 分开记录）。缺可靠来源版本时**省略 `object_version`**，不得伪造。来源映射与诊断定义引用 MOM-MCP 工单本体（权威落点见对齐设计第 3 节），宿主不复制映射表。

**只读快照的空游标**：单来源读取后重读、且无订阅时，快照返回 `cursor=null`、`publish_seq=null`、`events=[]`；需要续读时重新 Observe。`source_watermarks` 按 §4.1 `per_source` 语义记录各来源可续读位置或观测截至时间。`provenance` 取值在正式结果（`production`）与宿主夹具（`fixture`）间严格区分，界面据此区分真实与模拟/夹具（CH-P8）。

**公开错误映射**（已由宿主夹具与单站探针验证）：

| 错误码 | HTTP | 语义 |
|---|---|---|
| `ORDER_NOT_VISIBLE` | 404 | 来源内不可见；**不推断**该范围外对象是否存在 |
| `SOURCE_UNAVAILABLE` | 503 | 来源故障；只有该来源收到调用，**不回退到模拟数据**（MX-10） |
| `INVALID_SOURCE_RESPONSE` | 502 | 响应错配 |

与调用身份 401（凭据缺失/失效/撤销；**上游账号的 401 归类为来源不可用**，不是宿主身份失败）和跨世界/未授权引用 403 明确区分。

**重试姿势**：每次读取一次，不自动重试；失败后调用方可对同一绑定重新发起读取。宿主如需自动重试策略，按正式方案另行确定后修订本节。

## 8. 持久化与诊断

| 记录 | 最小字段与索引 |
|---|---|
| 绑定 | 租户、会话、世界、范围、模式、适配器实例 |
| 提案和审批 | 绑定、动作、前置条件、摘要、授权人、授予和到期时间、撤销记录 |
| 执行 | 执行 ID、提案和授权 ID、幂等键、状态、状态版本、确认策略、进度和证据 |
| 执行任务与子动作 | 执行 ID、动作键、原外部关联号、规范载荷、领取版本、尝试数、下次查证时间和回执 |
| 可见事件 | 世界、流、发布位置、稳定事件 ID、来源、时间和可见载荷 |
| 审核同步 | 世界、待同步的干预或修订引用、最后成功版本及重试信息 |

现有存储优先承载同一领域记录。新增存储按仓库要求附迁移。日志和运营视图支持用 `request_id`、`proposal_id`、`execution_id` 和外部关联号定位。常规日志只记凭据引用和必要业务信息。工厂实例变更、挂起时间、部分成功和答案同步延迟均保留诊断证据。

## 9. 交付与验收

先写验收用例与可执行测试，按 [测试规范](../testing/README.md) 同步用例、功能地图和证据状态。下列 WA 编号为设计验收编号，实施时分配仓库正式用例 ID。

| 编号 | 验收条件 |
|---|---|
| WA-01 会话路由 | 经现有会话或运营入口进入指定远程世界。跨世界游标、提案、执行和审批请求被拒绝 |
| WA-02 快照续读 | 快照、MOM 投递和公开水位对应同一发布边界。处理中断、重复交付和游标过期可恢复，事件有效应用一次 |
| WA-03 授权与并发 | 参数、方案、资源版本或授权变化导致执行拒绝。同一授权并发提交只产生一次业务执行。取消后待发子动作不发送，迟到回执记录事实且保留案例终态 |
| WA-04 恢复与幂等 | 同一存活工厂中响应丢失后返回原工单。部分回执可补齐。工厂重启后旧运行失败可见且不会误投新实例 |
| WA-05 DES 闭环 | 保留 RT-DES-08～11 及 RT-DESC-01～12 相关覆盖。新增正常会话到 MCP 的动态场景，证明已发生前缀不变、未来事件随干预改变、答案与干预一致。同分钟另有回归断言 |
| WA-06 生产确认 | 完成观测、经真实身份审批的工单创建及关联系统查证。覆盖正常、响应丢失、查询滞后和待人工对账 |
| WA-07 能力与可见性 | P0 显示固定锚点与可用干预能力，动态 DES 显示闭环能力。普通会话无法获取管理工具、未来事件、隐状态或审核答案 |
| WA-08 产品端到端 | 用户从正常会话入口完成查看、方案选择、审批及结果核验。运营桌面与案例卡能找到同一执行证据 |

先交付完整前端与协议 Mock，再依次替换 DES 读、DES 写与确认、生产只读和首个生产写动作。第一阶段验证前门和发布边界，第二阶段用动态 DES 验证协议保留现有物理闭环。跨工厂进程重启持续运行作为独立能力，需先完成可重放的持久检查点或日志，再开放 `durable` 声明。

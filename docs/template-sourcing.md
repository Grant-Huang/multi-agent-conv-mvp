# 流程模板从哪里来：Data Collection 发布快照、匹配卡、缺口回流

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-04 |
| 状态 | **方案稿（待用户批准）**——批准后本行改「有效」并按分期开工 |
| 来源 | 派工 [Issue #578](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/578)；用户 2026-12-04 确认（[原型对照决定](decisions/2026-12-04-prototype-review-outcomes.md) D-03「流程只来自 Data Collection 的发布快照，模型不现场编图」）；[可沉淀 DAG 报告](briefs/dag-relos-datacollection-bridge-report.html) 第 4、5 节 |
| 负责线 | 第 4 线（任务拆分与模板，[DESIGN.md](DESIGN.md) 第 9.6 节）；配合第 5 线（RelOS 组织知识） |
| 上位文档 | [DESIGN.md](DESIGN.md) 第 9.6 节（模板拆分与封闭选择）；[PRODUCT.md](PRODUCT.md)（宪章：模型不现场编图；人不确认不改线上模板） |

**一句话**：把 9.6 节「图是人手写的模板」补全为「图的唯一来源是 Data Collection 发布快照的注册模板（内置三张是本期手写种子，同受注册表管辖）；Router 封闭选择后必须经用户匹配卡确认；执行缺口只回流 Data Collection 候选池，永不自动改线上模板」。

## 1. 背景

9.6 节定了模板的**形态与执行**（JSON 模板、封闭选择、加载校验、信封汇合），但没回答**来源**：图从哪里来、谁维护、错了怎么改。原型 P2/P3 隐含的答案是模型现场编图，被 D-03 否决；正确来源是外部项目 Data Collection（采集制造专家真实工作流）发布的流程快照，经 RelOS 组织知识层强化后晋升为可执行模板（DAG 报告三态生命周期：Draft → Constrained → Executable）。

## 2. 定了什么

### 2.1 发布快照：模板按版本注册，来源唯一

1. **注册表是唯一权威**：运行时只执行注册表里的模板；注册表条目 = `{template_id, version, source, template_json, promoted_at, evidence_ref}`。9.6 的加载校验（无环 / capability 命中 / 分支 ≤ 槽位 / 字段闭合）在注册时执行，注册表内条目不再重复校验。
2. **来源枚举**：`source = builtin | data_collection`。
   - `builtin`：现有内置三张（quote / stop_line / release，`builtin_templates.rs`）——它们是本期手写种子，**不是独立来源体系**，注册后与快照模板同规则管辖；后续新增 builtin 视为人工走 Data Collection 同级的注册流程（PR 评审 + 校验）。
   - `data_collection`：Data Collection 发布的流程快照，**按版本注册、钉版本、不静默覆盖**（同 `template_id` 新版本 = 新条目，旧版本保留供案例追溯）。
3. **版本留痕**：案例卡与任务记录已存的 `template_id` 本期不带版本字段（保持既有接口不变）；注册表按「注册时间最近的可执行版本」解析运行时引用——案例追溯旧版本由注册表按时间对齐（实现卡给出精确口径）。**不改 `AgentAdapter` trait 与既有 HTTP 接口签名**。
4. **运行时不变量（验收红线）**：Router 输出 `template_id` 为空或未注册 → 整单退回单 agent（9.6 既有语义）；**不存在任何代码路径让模型生成或修改流程图结构**。

### 2.2 匹配卡：封闭选择之后，用户确认之前

1. **流程**：Router 封闭选择（`{template_id, deliverable, slots_ok}`）命中模板 → **不直接拆分执行**，先向用户呈现匹配卡；用户确认后才进入模板拆分。`template_id` 为空或 `slots_ok=no` → 不出卡，退回单 agent（与 9.6 一致）。
2. **卡片内容**：模板名（deliverable）、版本、来源（`data_collection` 快照的发布时间 / `builtin`）、分支数与各路交付物、`required_slots` 缺口提示。只呈现已注册模板的声明内容，**不含模型生成的工序描述**。
3. **确认语义**：用户确认 = 批准一次拆分执行，不是批准模板本身；拒绝 = 本轮退回单 agent（记录拒绝原因候选，供回流参考，见 2.3）。会话级「记住选择」不做（每任务独立确认，避免静默扩权）。
4. **入口与事件**：卡片走桌面任务侧确认卡（C2 动作网关既有模式：绑定 revision、幂等、`decided_by` 落库）；事件名 `template.match_proposed` / `template.match_confirmed` / `template.match_rejected` 登记 [DESIGN.md](DESIGN.md) 第 10.3 节，关联 `task_id`。
5. **夹具期口径**：真实身份落地前（#397 S4 前），匹配卡确认人按夹具身份记录并按 B4 标「测试身份」。

### 2.3 缺口回流：只进候选池，不自动改线上

1. **触发**：执行中登记的缺口（信封 `missing` 分支、join 缺字段、用户在匹配卡拒绝并给出原因、轨迹中反复出现的失败边）作为**候选**回传 Data Collection。
2. **回流载体**：复用 9.6 信封与任务轨迹，新增只读导出口（实现卡定字段）；**候选永远不直接进入注册表**。
3. **闭环**：Data Collection 修订草稿 → RelOS 审核（置信度 + 人审）→ 走 2.1 的快照注册流程重新晋升——**改模板的唯一路径是再走一次晋升门槛**（DAG 报告：回流不得自动改写线上模板，与 9.6「人不确认就不改」一致）。

### 2.4 与 RelOS 的接口边界（第 5 线）

| 事项 | 归属 |
|---|---|
| Draft → Constrained 的关系强化、置信度、人审 | 第 5 线（RelOS） |
| 晋升决策的输入（confidence_min、reviewers、active 状态） | 第 5 线产出，注册时作为 `evidence_ref` 存档 |
| Executable 晋升校验与注册 | 第 4 线（本设计 2.1；实现卡 `POST /templates/promote` 概念接口见 DAG 报告 5.3，**字段沿用 5.2 晋升契约**：workflow_id+版本 → `id`、交付物 → `deliverable`、并行簇 → `branches[]`、单路步骤 → `serial_steps`、角色需求 → `capability`、产出/证据槽 → `output_required`+信封、RelOS 置信度 → 晋升门槛元数据） |
| 运行日志/missing 回流 RelOS | 第 4 线导出（2.3），第 5 线消费 |

边界原则：RelOS 关系**只用于晋升决策**，不作为运行时执行边源；运行时的边只存在于注册模板的 JSON 里（9.6 既有原则）。

## 3. 分期（方案批准后另开实现卡）

| 期 | 内容 | 交付 |
|---|---|---|
| T1 | 注册表版本化（source/version/evidence_ref）+ builtin 三张迁移为注册条目（行为兼容，既有 RT-TPL-11~16 全绿） | RT 用例：版本钉扎、未注册退回、同 id 新版本不覆盖旧案例追溯 |
| T2 | 匹配卡确认闸（Router 命中 → 卡 → 确认 → 拆分）+ 三个事件埋点 | RT 用例：命中出卡、拒绝退回单 agent、确认后拆分；E2E 侧栏确认卡 |
| T3 | 晋升注册接口（概念接口 5.3 落地，含校验链）+ 缺口回流导出 | RT 用例：校验链拒绝 / pending_human / registered 三态 |

依赖说明：T2 的确认卡复用 C2 网关模型（#198 既有），无新增审批模型；T3 的 `POST /templates/promote` 是新增公开接口，**实现卡开工前按 AGENTS.md「修改范围」单列方案**。

## 4. 明确不做

- 模型现场编图 / 运行时生成未注册流程图（D-03 红线）。
- 自动晋升、自动改写线上模板（回流必走晋升门槛）。
- 基础库（D-04：本期不做）；按分数选人、指派给人（D-07）。
- Data Collection 对接代码（实现另开单）。
- 会话级「记住模板选择」。

## 5. 出问题先看

- 模板没被选中：Router 输出 `template_id` 是否为空 → 注册表有无该 id 的**可执行**版本 → 匹配卡是否被拒绝。
- 案例追溯版本对不上：注册表 `promoted_at` 时间对齐口径（T1 实现卡）。
- 事件缺失：DESIGN 10.3 `template.match_*` 是否登记、`task_id` 是否关联。

## 6. 变更记录

| 日期 | 变化 | 关联 |
|---|---|---|
| 2026-12-04 | 方案稿新建（#578，待用户批准） | #578、D-03、DAG 报告第 4/5 节 |
| 2026-12-05 | 方案随 PR #624 合并获批；T1 落地：TemplateRegistry 版本化（RegisteredTemplate{source,version,promoted_at,evidence_ref}；解析视图取最新版、完整历史可追溯；register_versioned 校验来源枚举与模板合法性）；RT-TPLSRC-01~03（Red→Green：Red=现状 new() 同 id 报「模板 id 重复」）。RT-TPL-11~16 与 lib 全绿（行为兼容） | #578、#624 |

# 会话内 @ 指名专业 Agent 直接回答（方案稿）

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-04 |
| 状态 | **方案稿（待用户批准）**——批准后按分期开工；公开接口口径如获批不变更则免再批 |
| 来源 | 派工 [Issue #590](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/590)；[决定 2026-12-04-agentone-single-user](decisions/2026-12-04-agentone-single-user.md) 第 4 条（D-08 / D-08a，用户确认）；[#577](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/577) |
| 负责线 | 第 4 线（路由与决策）；配合第 1 线（输入框 @ 选择与署名展示，等本方案接口约定） |
| 上位文档 | [multi-agent-roles.md](multi-agent-roles.md)（C-Agent / Decision Harness 职责）；[DESIGN.md](DESIGN.md) 第 9 节（Router 封闭选择）；[宪章 v1.7](PRODUCT.md) CH-P2（**已含**「用户可以在任何会话里主动 @ 某个专业 Agent 并由它直接回答」）、CH-P3（出错就报错，不悄悄换人——2.2 的「不静默回退」即此条款落地）、4.1（人与人的协作暂不做） |

**一句话**：消息文本里的 `@名字` 是**用户对执行者的指名**，优先级高于 Router 分类选择——被指名的已注册 Agent 直接回答并署名；名字不存在/有歧义时明确报错提示，绝不静默回退；风险闸门与批准链路一律照走，指名不绕过围栏。

## 1. 现状与缺口

- 消息文本没有任何 @ 识别；`router.rs` 只按任务分类（`route()` 封闭选择）选执行角色，不接受用户指名。
- 「专业 Agent」没有可被指名的对象：现有的是执行角色（`general` / `reviewer` / …）与注册的 Agent 卡片（`registry.cards()`：内置 + ACP/CLI 准入 agent）。
- 代码事实：2026-12-04 master `21c6aae` 上 `grep -rniE "mention|@agent|at_agent" crates web/src` 无相关实现。

## 2. 定了什么

### 2.1 「专业 Agent」最小模型

指名对象 = **注册表里的 Agent 卡片**（与 `docs/multi-agent-roles.md` 的部件对应，不新建体系）：

| 字段 | 来源 | 说明 |
|---|---|---|
| `agent_id` | 卡片 id（内置如 `general`；接入如 `hermes@office-pc`） | 指名的规范名 |
| `display_name` | 卡片显示名 | `@` 匹配的别名之一 |
| 署名 | 卡片显示名 | 轨迹与结论署名用（CH-P2） |
| 能答范围 | 卡片能力声明（capabilities/roles） | 仅用于匹配卡/提示展示，**不做指名时的能力校验拒绝**（用户指名优先，答不好是质量问题不是权限问题） |

不做：agent 间互相 @（群聊）、专业 Agent 主动插入当前会话（D-08：主动意见走内省候选 → 提醒管道 → 私聊，不在本方案）。

### 2.2 解析与路由

1. **解析**（`conversation.rs` 回合入口，Router 之前）：从消息文本提取 `@<token>`（token = 非 blank 字符序列；支持中文显示名）。匹配顺序：`agent_id` 精确 → `display_name` 唯一精确；**多义或不存在 → 回合直接失败**，给用户明确提示（列出可指名的 agent 或歧义候选），不静默回退到 Router。
2. **路由**：解析命中 → `RouteDecision.execution_role` 直接定为被指名 agent（等价于 Router 分类被用户覆盖），`reason` 记 `mentioned:<agent_id>`；**风险规则、policy 审批、执行组调度照走**——指名只决定「谁回答」，不改变「怎么被允许」。
3. **消息文本**：@ 前缀从发给模型的问题文本中剥离（模型不该看到指令性记号）；原始文本留轨迹。
4. **署名**：回合产出（助手消息、任务轨迹事件）带回答 agent 的 `agent_id` + 显示名；第 1 线按此字段展示署名（接口约定见第 4 节）。

### 2.3 明确不做

- 专业 Agent 主动发言进当前会话（D-08：内省候选 → 私聊，另一条链）。
- agent 之间互相 @ / 自由群聊（宪章 4.1）。
- 「@ 所有人」之类广播语义。
- 输入框 @ 补全与署名 UI（第 1 线，等本方案接口约定）。

## 3. 分期（方案批准后另开实现卡）

| 期 | 内容 | 交付 |
|---|---|---|
| M1 | 解析 + 指名路由 + 不存在/歧义明确报错；Red 用例先行（RT-MENTION-01：@名字 由该 agent 回答且署名；RT-MENTION-02：@ 不存在名字有明确提示不静默回退；RT-MENTION-03：指名回合仍走风险补齐与审批闸） | `conversation.rs` / `router.rs`；事件名 `conversation.mention`（DESIGN 10.3 登记，关联会话 ID） |
| M2 | 轨迹与结论署名字段贯通（回合产出与任务事件） | RT-MENTION-04：轨迹含 agent_id 与显示名 |
| M3 | （配合第 1 线）输入框 @ 选择与署名展示联调 | 第 1 线主责 |

## 4. 对第 1 线的接口约定（本方案批准即冻结）

1. **识别口径**：`@<token>`，token 到空白符为止；显示名含空格的 agent 以 `agent_id` 指名为准（UI 选择器直接插入 `agent_id`）。
2. **错误反馈**：HTTP 回合响应在指名失败时返回 `400` + `{"error": "…", "candidates": [可指名 agent 列表]}`（**响应体新增字段，不改既有字段与签名**）；UI 端据此提示。
3. **署名展示**：助手消息视图新增 `answered_by { agent_id, display_name }`（可空=非指名回合）；SSE 轨迹事件同字段。

## 5. 出问题先看

- @ 没生效：`conversation.mention` 事件是否发出 → 匹配是 id 还是 display_name → 是否被歧义/不存在分支拦下。
- 指名回合被拒：看 policy 审批与风险日志（指名不绕过围栏，属预期行为而非 bug）。

## 6. 变更记录

| 日期 | 变化 | 关联 |
|---|---|---|
| 2026-12-04 | 方案稿新建（#590，待用户批准） | #590、D-08/D-08a、#577 |
| 2026-12-05 | M2 落地：消息视图按任务 Assignment 派生 answered_by{agent_id, display_name}（an-core AgentSignature，bindings 重生成；零 schema 变更），委派回复一律署名（CH-P2 一般原则）；RT-MENTION-04 | #590 |
| 2026-12-04 | 方案随 PR #625 合并获批；M1 落地：`runtime/src/mention.rs`（解析+类型化错误）→ `RouteDecision.preferred_agent`（an-core 纯增量，bindings 重生成）→ `registry.rs acquire_for` 首选参数（指名忙碌只等它不回退、不在组内明确报错 CH-P3）→ `orchestrator.rs` 调用点传提示 → `conversation.rs` 入口解析（失败回合不落消息）→ `router.rs route_mentioned`（跳过模型封闭选择，风险规则与 Policy 闸照走）→ `lib.rs` 400+candidates；RT-MENTION-01~03（integration，conversation 块）+ mention 单测 3 + 租约首选单测 3；事件 `conversation.mention` / `mention_failed` 入 DESIGN 10.3 | #590、#625 |

# 「私聊」就是「我的助理」消息流：专业 Agent 主动意见投递到这里

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-04 |
| 来源 | 用户采纳（2026-12-04，助手给出三个方案并推荐方案 1，用户答复“按推荐”）；“@ 直答归第 4 线”同样为用户采纳 |
| 状态 | 有效（写入路径与来源署名列待后续 PR，该 PR 动 `store.rs`，须先出方案经批准） |
| 影响范围 | `docs/ai-desktop/DESIGN.md` 第 7.2 节；「我的助理」面板；统一提醒管道出口；`desktop_assistant_messages` 表；第 4 线路由 |
| 相关设计 | [ai-desktop/DESIGN.md 第 7.1、7.2 节](../ai-desktop/DESIGN.md)；[决定 2026-12-04-agentone-single-user](2026-12-04-agentone-single-user.md) 第 4 条 |

**一句话结论**：决定 2026-12-04-agentone-single-user 里说的“私聊”，定为现有「我的助理」面板里的消息流，不新增会话类型；专业 Agent 主动意见经内省闸门和统一提醒管道，署名后投递到这里，不进入当前会话。

## 背景

- 上一份决定要求专业 Agent“主动想说的话只以内省方式发到私聊，不打扰当前会话”，并在“决策依据”第 7 条标注：私聊作为投递目标是否已存在“**推断**，未核对”。
- **统一提醒管道**：所有主动消息（提醒、任务通知、内省候选）的唯一出口，设计见 `docs/ai-desktop/DESIGN.md` 第 7.1 节。
- **内省闸门（5.2b）**：内省候选要先经“预览→确认”才能进管道（同文件第 5 节 `POST /memories/{id}/confirm`）。

## 问题

“私聊”没有定义：是现有的还是新建的、怎么进入、未读怎么算。不定义，第 1 线无法设计投递出口，第 4 线也无法确定署名字段。

## 决策依据

1. 代码事实：设计文档第 5 节已有 `GET /assistant/messages`、`GET|POST /assistant/messages/read`，列表带 `read` 与 `unread_count`，已读跨端记录（T-73）。
2. 代码事实（2026-12-04，master `21c6aae`）：`crates/runtime/src/store.rs` 建有 `desktop_assistant_messages` 表，除夹具种子（`INSERT OR IGNORE`）外没有任何生产写入路径；`grep -rn "私聊" web/src docs/ai-desktop` 无前端入口或设计定义；代码里 `agent_chat` 等是 agent 之间的对话，不是用户私聊。因此上一份决定的“推断”不成立：私聊不是现成对象，但落点和未读机制是现成的。
3. 设计事实：7.1 节已写投递目标含“助理消息”，并写“普通建议经去重与注意力策略后写入个人会话”。
4. 用户 2026-12-04 回复：“按推荐，先做②改名”，推荐项即方案 1，并包含“@ 直答开派工单给第 4 线”。
5. 代码事实：全仓没有 @ 某个 agent 的识别与路由（`grep -rniE "mention|@agent|at_agent" crates web/src` 无实现），路由器在第 4 线；故 @ 直答不能由第 1 线顺手做。

## 定了什么

1. **私聊 = 「我的助理」面板消息流**，沿用已有的未读数与跨端已读，不新增会话类型、入口或未读算法。
2. 专业 Agent 主动意见：内省候选 → 5.2b 闸门 → 7.1 管道 → 私聊，带署名，内省候选标“待核实”；不进入当前会话。
3. 落地需要：`desktop_assistant_messages` 增加来源署名列（带迁移）和写入方法；管道出口接这张表。这改 `store.rs`，**先出方案、经用户批准再做**。
4. @ 直答由第 4 线负责路由与回答（派工单 [#590](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/590)）；第 1 线只做输入与署名展示。

## 简单设计

```
专业 Agent 主动意见
   └→ 内省候选（待核实）
        └→ 5.2b 预览→确认闸门
             └→ 7.1 统一提醒管道（去重、频控、静默、优先级）
                  └→ desktop_assistant_messages（带来源署名）
                       └→ 「我的助理」面板 = 私聊；unread_count 照旧
```

## 没选什么

| 做法 | 为什么没选 |
|---|---|
| 每个专业 Agent 一个独立私聊会话 | 要新增会话类型、入口、未读，`store.rs` 改动更大；单人场景下收益不明显 |
| 一个固定的“专业 Agent 私聊”会话（类似运营频道） | 多一个固定入口，与 CH-P2“只面对一个入口”有张力 |

## 影响与后续

- 第 1 线：#577 第三个 PR（署名列、写入方法、管道出口），先出方案。
- 第 4 线：[#590](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/590) @ 路由与专业 Agent 最小模型。
- 同族文档 `ai-desktop/PLAN.md`（C1 “组织身份……频道”）、`FEATURE_MAP.md`（AD-SOURCES 两角色撤权）、`MOCK_REGISTRY.md`（M4）仍含多人前提，涉及用例改动，另行处理。

## 出问题先看

- 专业 Agent 消息出现在当前会话：查 7.1 管道投递目标是否误写进会话消息而不是 `desktop_assistant_messages`。
- 私聊未读数不对：查 `GET /assistant/messages` 的 `unread_count` 和 `read` 记录。

## 变更记录

- 2026-12-04：新建。

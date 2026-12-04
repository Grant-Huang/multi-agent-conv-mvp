# #515（R-20261127-M7）历史检索/删除/更正按会话归属过滤 + 硬删除审计

| 项目 | 内容 |
|---|---|
| 主线 | 第 5 线（conversation-memory / 内省与分层记忆） |
| 授权来源 | Issue #515（夜间评审 2026-11-27 PR #497 交接清单第 10 条，主线 #2 派工）；store.rs 高风险方案已贴 issue 并经用户批准（AskUserQuestion「批准，开工」，2026-12-04 会话） |
| 决策依据 | 冻结需求 REQ-conversation-memory-05「只检索本人」（用户已确认冻结）；5.2a principal 作用域先例（desktop_memories.principal_id + `principal_or_local` 夹具头） |
| 基线 | `origin/master` `e3e392b`，隔离 worktree `../line5-t515`（分支 `cursor/line5-t515-principal-scope`），独立 CARGO_TARGET_DIR |
| 日期 | 2026-12-04（America/Vancouver） |
| 用例 | RT-L2H-07 / RT-L2H-08 / RT-L2H-09（一用例一文件：`docs/testing/cases/`） |

## 缺陷与修复

- `conversations` / `messages` 表原无归属列，REQ-05「只检索本人」没有数据基础；`search_history` 全库全文匹配、`delete_message` 只校验 role=user、`correct_message` 不校验归属、`search_history_api` 的 `_headers` 未用——任何 principal 可检索/删除/更正他人消息。
- 修复：`conversations` 补 `principal_id TEXT NOT NULL DEFAULT 'local'`（幂等迁移，照 tasks.context 补列写法；存量单用户 = LOCAL_USER，无头请求行为不变）；`create_conversation_for` / `list_conversations_for` / `search_history_for` / `delete_message_for` / `correct_message_for` / `conversation_owner`；桌面入口（建会话 / 列表 / 消息读取 / 检索 / 删除 / 更正 / 导入）全部按 `principal_or_local(&headers)` 过滤；非本人消息删除与更正返回 404（不泄露存在性），本人消息但不可删（AI 回答/系统事件）保持 403；硬删除写 `history.message_deleted` 审计事件（events 表，只记 id 与归属，不含正文；DESIGN 第 10 节已登记）。

## Red（剥离过滤/审计后的中间态，既有用例不受影响）

`cargo test -p an-server --test history_search rt_l2h_0`（过滤逻辑临时剥离、API 面不变）：

```
test rt_l2h_07_history_scoped_to_principal ... FAILED   # bob 可检索到 alice 的消息、alice 看到 LOCAL_USER 命中、列表/消息读取不设防
test rt_l2h_08_cross_principal_delete_and_correct_denied ... FAILED   # bob 删除/更正 alice 的消息返回 200（越权成功）
test rt_l2h_09_hard_delete_writes_audit_event ... FAILED   # 硬删除无审计事件
test result: FAILED. 7 passed; 3 failed
```

既有 RT-L2H-01～06 全部保持 ok（剥离只复现目标缺陷，日志 `/tmp/t515-red3.log`）。

## Green（完整实现）

```
cargo test -p an-server --test history_search
test rt_l2h_07_history_scoped_to_principal ... ok
test rt_l2h_08_cross_principal_delete_and_correct_denied ... ok
test rt_l2h_09_hard_delete_writes_audit_event ... ok
test result: ok. 10 passed; 0 failed        # 既有 L2H-01～06 全部原样保持通过
cargo test -p an-server --test personal_memory → 15 passed（记忆生命周期与隔离不受影响）
```

## 与相关卡的关系

- #534（回答资料查询接口）：无冲突——本方案只给 conversations/messages 补归属列与过滤，不动 materials_injections、不加业务新表；建议 #534 查询同样按 principal 过滤。
- #563（exec_block 闸门）：无交叠（conversation.rs 注入路径 vs 历史检索/删除面）。

## 环境与超时/取消说明

- 测试不经子进程；全部为进程内 axum + SQLite（:memory: 不适用——本套件用临时文件库以直读 events 表，见 boot_with_db）。

# 证据：#397 P2/S2b 任务面与事件面按身份过滤（RT-IDEN-10～14）

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-04 |
| 分支 | cursor/line4-issue397-s2（含 S2a，叠在 PR #591 之上） |
| 用例 | RT-IDEN-10～14（integration，`crates/server/tests/task_scope.rs`）；定义见 `docs/testing/cases/` |
| 口径 | 2026-12-04 用户批准：归属随会话派生（JOIN `conversations.principal_id`）、孤儿任务按 local、未授权读 404 不泄漏、approve 接 approve scope、events SSE 按会话归属过滤 |

## Red（S2b 实现前，任务/事件面全开放）

`CARGO_TARGET_DIR=target cargo test -p an-server --test task_scope`

```
test rt_iden_13_aggregate_hides_cross_principal_tasks ... FAILED
test rt_iden_10_task_list_scoped_by_conversation_owner ... FAILED
test rt_iden_12_task_actions_cross_principal_are_404 ... FAILED
test rt_iden_11_get_task_cross_principal_is_404 ... FAILED
test rt_iden_14_events_stream_filters_by_conversation_owner ... FAILED
test result: FAILED. 0 passed; 5 failed
```

失败断言摘录：任务列表 `left: 2 / right: 1`（alice 看到了两条）；get 他人任务 `left: 200 / right: 404`。

## Green（实现后）

```
test rt_iden_10_task_list_scoped_by_conversation_owner ... ok
test rt_iden_11_get_task_cross_principal_is_404 ... ok
test rt_iden_12_task_actions_cross_principal_are_404 ... ok
test rt_iden_13_aggregate_hides_cross_principal_tasks ... ok
test rt_iden_14_events_stream_filters_by_conversation_owner ... ok
test result: ok. 5 passed; 0 failed
```

## 行为兼容验收（an-server 全部套件）

`CARGO_TARGET_DIR=target cargo test -p an-server`

```
passed: 363 failed: 0（grep FAILED 计数 = 0）
```

关键回归面：`e2e.rs`（无头 local 全链路）、`desktop_replay.rs`（bus+事件流）、`desktop_b3.rs`（直插任务）、`task_aggregate.rs`（孤儿任务聚合，S1 注记兑现）、`history_search.rs`（#573 会话面）、`personal_memory.rs` / `desktop_acl.rs` / `identity.rs` / `authz.rs`（S1/S2a 口径）全绿。

## 实现要点

- `store.rs`（高风险文件，方案 2026-12-04 已批）：`task_owner`（LEFT JOIN + 孤儿折算 `LOCAL_USER`）、`list_tasks_for`（列名显式限定 `t.`/`c.` 避免 JOIN 歧义；保留 conversation_id 过滤与 LIMIT 200）、`conversation_owners`（事件流订阅快照）。
- `lib.rs`：`list_tasks` / `get_task` / `cancel_task` / `approve_task` / `review_verdict` 接归属闸（`require_task_owner` 辅助：他人任务与不存在任务同形 404）；`approve_task` 加 `authz` approve 范围闸（夹具全量，行为兼容）；`events` 按订阅时归属快照过滤（**fail-closed**：映射读取失败按空处理并记 warn；快照后新建会话的可见性属可接受限制，已在代码注释标注）。
- `desktop_api.rs`：`aggregate_tasks` 他人任务折入 `missing`（S1 落地时留注记的「identity 方案 S2 落地时统一过滤」由此兑现）。
- `authz.rs`：`Resource::Task` + `AuthorizeStore::task_owner`（归属即授权）。

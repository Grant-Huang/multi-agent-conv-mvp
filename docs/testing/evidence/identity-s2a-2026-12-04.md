# 证据：#397 P2/S2a scopes 契约化 + authorize 通用授权入口（RT-IDEN-03）

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-04 |
| 分支 | cursor/line4-issue397-s2（基于 master，含已合并的 S1 #564 与 #573） |
| 用例 | RT-IDEN-03（unit，判定矩阵）；定义见 `docs/testing/cases/RT-IDEN-03.yaml` |
| 口径 | 2026-12-04 用户批准：S2 分两片，S2a=基建兼容片（零行为变化）；任务归属随会话派生（S2b）；未授权读 404 不泄漏（S2b） |

## Red（资源闸门恒 Deny 桩）

`CARGO_TARGET_DIR=target cargo test -p an-server --lib authz`

```
test authz::tests::rt_iden_03_default_principals_hold_all_scopes ... ok
test authz::tests::rt_iden_03_scope_gate_denies_missing_scope ... FAILED
test authz::tests::rt_iden_03_resource_gate_grant_and_fail_closed ... FAILED

test result: FAILED. 1 passed; 2 failed
```

含义：资源闸门未接授权表时，有授权身份的期望放行分支被拒（03a 的 read 放行、03b 的 Allow 断言失败）；scope 默认契约（03c）与桩无关先行通过。

## Green（真实资源闸门：授权表查询，fail-closed）

```
test authz::tests::rt_iden_03_default_principals_hold_all_scopes ... ok
test authz::tests::rt_iden_03_scope_gate_denies_missing_scope ... ok
test authz::tests::rt_iden_03_resource_gate_grant_and_fail_closed ... ok

test result: ok. 3 passed; 0 failed
```

## 行为兼容验收（接线后既有套件全绿）

`cargo test -p an-server --lib --test identity --test desktop_acl --test personal_memory --test desktop_read --test desktop_mem --test desktop_fixture_gate --test task_aggregate --test history_search --test desktop_c2`

```
lib(src unit,含 authz 3 用例)  15 passed
desktop_acl                    5 passed（含 alice 撤权后全 view 拒绝——get_evidence 的 authorize 闸与 store 判定同口径）
desktop_c2                     7 passed
desktop_fixture_gate           2 passed
desktop_mem                   12 passed
desktop_read                   7 passed
history_search                10 passed（#573 会话归属面不受影响）
identity                       2 passed（S1 口径不变）
personal_memory               15 passed
task_aggregate                 3 passed
```

## 过程发现与修复

- **惰性播种依赖**：证据授权数据随 `ensure_desktop_evidence_fixtures` 惰性写入；`has_active_evidence_grant` 初版未带播种，全新库上本机默认身份首次访问被误拒（RT-IDEN-01 无头=200 断言抓住）。修复：与既有 `*_for` 读路径同口径，先播种再查授权。
- authorize 用 `principal.id`（真实身份）判资源授权，端点响应回显仍走 `legacy_id` 兼容投影（S1 口径不变）。

## 变更面

- `crates/server/src/identity.rs`：`Scope {Read, Approve, Manage}` + `Principal.scopes`（默认全量）+ `org_scope`（预留，恒 None）
- `crates/server/src/authz.rs`（新）：`authorize(principal, action, resource, store) -> Decision`，范围闸门 → 资源闸门，fail-closed
- `crates/runtime/src/store.rs`：`pub has_active_evidence_grant`（高风险文件，方案 2026-12-04 已批；`grant_active` 开 pub 包装 + 播种对齐）
- `crates/server/src/desktop_api.rs`：`get_evidence` 接 Read 闸、`revoke_evidence` 接 Manage 闸（deny 复用既有 403 响应）

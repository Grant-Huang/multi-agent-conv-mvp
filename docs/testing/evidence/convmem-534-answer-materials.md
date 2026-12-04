# #534 回答级「本次参考了」：answer_materials 表 + 只读接口

| 项目 | 内容 |
|---|---|
| 主线 | 第 5 线（conversation-memory / 内省与分层记忆） |
| 授权来源 | Issue #534（第 1 线 #347 跨线阻塞派单）；store.rs 高风险方案已贴 issue 并经用户批准（AskUserQuestion「批准，先做 #534」，2026-12-04 会话） |
| 决策依据 | `docs/decisions/2026-11-26-memory-layers-and-history.md` §1 分层 / §3 场合表 / §6 可编辑面；宪章 CH-G1（每次回答能说明用了哪些记忆）、CH-G5（引用带时间与出处） |
| 基线 | `origin/master` `21c6aae`，隔离 worktree `../line5-t534`（分支 `cursor/line5-t534-plan`），独立 CARGO_TARGET_DIR |
| 日期 | 2026-12-04（America/Vancouver） |
| 用例 | RT-AMAT-01～04 + 夹具守卫（`docs/testing/cases/`，一用例一文件） |

## 实现

- 新表 `answer_materials`（answer_message_id 维度；只记 layer / source_id / title / at / unverified 元信息，**不记正文**；CREATE IF NOT EXISTS 无回填）。
- `Materials → answer_entries` 映射（session_materials.rs）：任务回执→L2 历史、个人记忆→L3 记忆、风格卡→风格、L5 发现→L5 发现（`unverified` = 注入时标「待核实」）。
- 回答路径（conversation.rs respond 分支）写出回答后按本轮收集结果落库；失败记 `answer.materials.record_failed`（WARN）不阻断回答；空轮不落；委派轮不落（走 tasks.exec_material 任务回查面）。
- 只读端点 `GET /api/desktop/v1/messages/{id}/materials`：L3 记忆按 `desktop_memories` 现状标 `active / revoked / expired / missing`（历史条目保留不删行——可说明性 CH-G1；新一轮自然不再出现，收集层既有降级已剔除 revoked/expired）；消息不存在 / 非 assistant / 非本人会话一律 404（identity `memory_scope()`，与 #573 口径一致）。
- an-core 导出 `AnswerMaterialItem` / `AnswerMaterialsView`（TS），`web/src/bindings/` 重生成两文件一并提交。
- DESIGN：11.1 补表行；10.3 补 `answer.materials.record_failed`；conversation-memory README「已落地切片」补一句。

## Red（基线实现，接口与表不存在）

`git checkout origin/master -- <5 个实现文件>` 后 `cargo test -p an-server --test answer_materials`：

```
test rt_amat_01_answer_materials_listed_by_answer_id ... FAILED   # 接口 404
test rt_amat_02_revoked_memory_marked_in_old_absent_in_new ... FAILED
test rt_amat_04_cross_principal_answer_materials_404 ... FAILED   # bob 查到 404 属巧合通过面之一，但 alice 本人 200 断言失败
test amat_fixture_memory_actually_collected ... FAILED            # 防假绿守卫：留痕不存在
test rt_amat_03_unknown_or_non_answer_id_404 ... ok               # 404 守卫在基线也为真（防未来回归），预期内
test result: FAILED. 1 passed; 4 failed
```

（日志 `/tmp/t534-red2.log`，2026-12-04T0x:xxZ。RT-AMAT-03 断言的 404 语义在基线由「无此路由」满足，其价值在 Green 后防回归。）

## Green（完整实现）

```
cargo test -p an-server --test answer_materials
test result: ok. 5 passed; 0 failed
cargo test -p an-server --test history_search / personal_memory / session_materials
→ 10 / 15 / 8 全绿（相邻面不受影响）
cd web && npm run test:map → Feature map valid: 34 features, 122 browser cases；registry built: 640 cases
```

## 与第 1 线（#347）的接口约定

- 响应形状：`{answer_message_id, conversation_id, materials: [{layer, source_id, title, at, unverified, status}]}`；`layer ∈ {L1 摘要, L2 历史, L3 记忆, L4 组织, L5 发现, 风格}`；`status` 仅 L3 层非空（`active / revoked / expired / missing`），前端按 status 显示「已撤回 / 已过期」徽标。
- TS 类型已导出：`web/src/bindings/AnswerMaterialItem.ts`、`AnswerMaterialsView.ts`。合并后第 5 线在 #347 留言告知。

## 环境与超时/取消说明

- 测试为进程内 axum + `:memory:` SQLite + 本机 mock LLM；不经子进程。

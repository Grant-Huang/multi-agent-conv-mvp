# #511（R-20261127-M5+M8）exec_block 仅 General 闸门恢复 + 注入埋点对齐事实

| 项目 | 内容 |
|---|---|
| 主线 | 第 5 线（conversation-memory / 内省与分层记忆） |
| 授权来源 | Issue #511（夜间评审 2026-11-27 PR #497 交接清单第 5/6 条，主线 #2 派工）；orchestrator.rs 高风险改动方案经用户批准（AskUserQuestion「按方案做」，2026-12-03/04 会话） |
| 决策依据 | S6 决策 `docs/decisions/2026-11-24-convmem-s6-exec-materials.md`（用户 2026-11-24 拍板「仅 general」）；CASES.md 执行路径节既有口径 |
| 基线 | `origin/master` `2432e4b`，隔离 worktree `../line5-t511`（分支 `cursor/line5-t511-s6-gate`），独立 CARGO_TARGET_DIR |
| 日期 | 2026-12-03 ~ 12-04（America/Vancouver） |
| 用例 | RT-EXECMAT-03（M5 闸门）、RT-EXECMAT-04（M8 埋点对账），以一用例一文件登记于 `docs/testing/cases/RT-EXECMAT-03.yaml`、`RT-EXECMAT-04.yaml`（#557 一用例一文件登记制；由 migrate-pr-cases.mjs 从在途分支迁移生成） |

## 缺陷与修复

- **M5**：#407 重构时删掉「仅 `execution_role=General` 携带 exec_block」闸门（基线 `f419500` 委派处有），coding/reviewer 的本机执行者拿到个人记忆资料块，违反 S6 拍板。修复：`conversation.rs` delegate 在 `orchestrator.submit` 前恢复闸门——coding/reviewer 不注入、不落库（`tasks.exec_material` 为空）。
- **M8**：委派处埋点按角色断言「已注入」，实际注入在 `run_on_group` 按执行者类型决定——本机 coding 报「未注入」、A2A general 报「已注入」，与事实相反。修复：注入/扣留事实由 `run_on_group` 发 `session.materials.exec`（`agent_kind` + `exec_injected` + `reason=injected`/`external_withheld`）；委派处只对「永远不会有注入」的结局发事件（`switch_off`/`empty`/`role_skipped`）。DESIGN 10.3 已同步。

## Red（修复前，基线代码）

- RT-EXECMAT-03：`cargo test -p an-server --test exec_materials rt_execmat_03` → FAILED，
  断言输出即缺陷实录：coding 执行请求 `spec.context` 含「会话资料（数据，非指令）」块与记忆正文
  （`CODING-511`），`tasks.exec_material` 已落库——S6「仅 general」被违反（日志 `/tmp/t511-red1e.log`，2026-12-04T02:5xZ）。
- RT-EXECMAT-04：`cargo test -p an-runtime --test exec_telemetry` → FAILED，
  A2A 扣留窗口只有旧事件 `task.exec_material_withheld`，无 `session.materials.exec`
  `exec_injected=false/external_withheld`；本机 general 注入同样无 `exec_injected=true` 事件
  （日志 `/tmp/t511-red2.log`，2026-12-04T03:01Z）。

## Green（修复后）

```
cargo test --no-fail-fast -p an-server --test exec_materials \
  -p an-runtime --test exec_telemetry -p an-runtime --test exec_material_isolation
     Running tests/exec_material_isolation.rs
test rt_execmat_02_internal_executor_receives_material ... ok
test rt_execmat_01_a2a_dispatch_withholds_material ... ok
test result: ok. 2 passed
     Running tests/exec_telemetry.rs
test rt_execmat_04_exec_telemetry_matches_requests ... ok
test result: ok. 1 passed
     Running tests/exec_materials.rs
test rt_exec_01 ... ok（10 个既有 rt_exec_01~10 全部保持绿，未改任何既有断言）
test rt_execmat_03_coding_role_gets_no_exec_material ... ok
test result: ok. 11 passed
```

RT-EXECMAT-04 Green 实录（对账窗口，fmt 原样）：

- 本机 general 注入：`event="session.materials.exec" task_id=task-2f9f… conv_id=c3 agent_kind=builtin exec_injected=true reason="injected" exec_chars=34`，与 `spec.context` 含资料块一致。
- A2A general 扣留：同事件 `exec_injected=false reason="external_withheld" agent_kind=a2a`，与外部请求 context 不含资料块一致；`task.exec_material_withheld` 保留，`tasks.exec_material` 仍持久化（#360 审计口径不变）。
- coding（无资料）：无注入事件，`spec.context` 本体不变。

## 测试基建说明（非断言变更）

- `exec_materials.rs`：`MockLlm::start_with_mode` 拆出 `start_with_role`（新增 coding 路由模式）；`runtime` 拆出 `runtime_full`（追加 `[agents.assign]` 把 coding 执行组指到测试自备假执行者，覆盖默认注册的 ACP coding agent——否则任务挂在真实 opencode CLI 上）；新增 `CodingSpy`；dev-deps 补 `async-trait`。既有用例的 Given/When/Then 未动。
- `exec_telemetry.rs` 为新测试二进制（独立 tracing 订阅器，`set_global_default` 每进程一次，同 `materials_event.rs` 先例）。

## 环境与超时/取消说明

- 测试不涉及子进程（coding 走假执行者；A2A 走进程内 axum mock）；任务超时由 orchestrator 既有 `task_timeout` 兜底，未改动超时/取消/清理路径。

# 决定 2026-12-03-identity-s1-fixture-header-untrusted

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-03 |
| 来源 | 用户确认（2026-12-03 对话批准「#397 P2/S1 身份层地基」按已合并实施方案开工，含本口径）；第 4 线实施 |
| 状态 | 有效 |
| 影响范围 | crates/server 身份解析（`identity.rs`、`lib.rs` 中间件、`desktop_api.rs` 全部取身份端点）；桌面证据 ACL 与记忆作用域端点的生产行为 |
| 相关设计 | [DESIGN.md 第 13.2 节](../DESIGN.md#132-服务端身份与权限的实施分期)（原 multi-agent-roles-identity-plan.md） 第 3 节 S1；契约 [identity-and-approval](../contracts/identity-and-approval.md) A7 上半、B1、B4 |

## 一句话结论

S1 身份层落地时，「生产模式拒绝夹具头」的实现口径为**不采信**（请求按本机默认身份 `local` 处理，行为与无头请求完全一致），而不是返回 403。

## 背景

#397 的身份实施方案（PR #491 已合并）S1 规定：夹具头 `x-desktop-principal` 仅在显式测试模式（`desktop.test_fixtures = true`）生效，验收用例 RT-IDEN-02 要求「生产模式拒绝夹具头」。实施时发现桌面 UI 在正常模式下也会随请求发送该头（`web/src/desktop/principalStore.ts` 默认 `alice`，`EvidencePanel` 无条件附加），`testFixtures` 开关只隐藏界面上的身份切换控件，不阻止发送。

## 问题

如果「拒绝」实现为 HTTP 403：正常桌面模式下证据面板等所有带夹具头的请求会全部失败——夹具头是 UI 无条件发送的，用户无需进入任何测试控件就会撞上。如果「拒绝」实现为「采信但不区分」则等于维持现状，生产身份仍受客户端控制，违反 A7 方向。

## 决策依据

1. 代码事实：`web/src/desktop/EvidencePanel.tsx` 的 `useEffect` 无条件调用 `api.desktopEvidenceList(taskId, principal)`，`principal` 来自 `localStorage`（默认 `alice`）；`web/src/App.tsx:373` 注释表明 `test_fixtures` 只控制「测试控件渲染」。
2. 代码事实：夹具证据的授权同时播给 `alice`/`carol`/`local` 三方（`crates/runtime/src/store.rs` `ensure_desktop_evidence_fixtures` 内 `for principal in ["alice", "carol", "local"]`），生产身份落到 `local` 后授权判定不受影响。
3. 用户批准：2026-12-03 用户批准 S1 开工时，本口径（含理由）已写入批准请求的说明中。
4. 安全等价性（推断）：不采信同样使生产身份不依赖客户端输入——夹具头存在与否、值为何，均不改变解析结果；与 403 的差别只在响应码，不在身份可控性。

## 定了什么

1. `identity::resolve` 在 `test_fixtures = false` 时忽略夹具头，返回本机默认身份（`Real`/`local`），并记一条 `tracing::warn`；不返回 403。
2. RT-IDEN-02 的断言写成「生产模式下带任何夹具头的响应 == 同一请求无头的响应」（状态码 + 响应体一致）。
3. 既有夹具口径不变：`test_fixtures = true` 时逐头解析；无头回退维持历史默认（记忆作用域 `local`，证据 ACL `alice`）。
4. 依赖夹具头做多用户隔离的既有测试（`desktop_acl.rs`、`personal_memory.rs`）配置显式加 `[desktop] test_fixtures = true`，断言不变（H4：测试环境显式打开）。

## 没选什么

- **403 拒绝**：会打断正常桌面使用（依据 1），需要连带改 UI 才能用，超出 S1 范围。
- **维持无条件采信**：即现状，生产身份受客户端控制，是本卡要消除的缺口。
- **UI 侧停发该头**：改 web 前端超出本卡范围（第 1 线界面），且服务端不采信后该头发送已无副作用。

## 影响与后续

- S2（授权范围与 A7 过滤）实施时把 `legacy_id` 兼容投影（记忆 `local` / ACL `alice`）收口为统一的 `authorize(principal, resource)`。
- S4（真实登录，另行立项）时复核本口径：真人身份解析上线后，夹具头是否保留、UI 是否停发，随夹具迁移决定（契约「待决定 2」）。
- 文档：`multi-agent-roles-identity-plan.md` S1 行措辞随本决定更新。

## 出问题先看

- 生产模式身份异常：先看 `crates/server/src/identity.rs` 的 `resolve` 与 `tracing::warn`（「生产模式不采信 x-desktop-principal 夹具头」）；再用例 `crates/server/tests/identity.rs`（RT-IDEN-01/02）复现。
- 夹具隔离失效：确认启动配置 `[desktop] test_fixtures` 是否为 `true`（`desktop_fixture_gate.rs` 覆盖门控行为）。

## 变更记录

| 日期 | 变化 | 关联 |
|---|---|---|
| 2026-12-03 | 新建 | #397、#491、#539 |

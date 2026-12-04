# 服务端身份认证与权限：实施方案（范围、分期、解锁顺序）

| 项目 | 内容 |
|---|---|
| 日期 | 2026-11-27 |
| 状态 | **有效**（2026-12-03 用户批准；S1 已按期开工，见第 6 节变更记录） |
| 来源 | 派工 [Issue #397](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/397) 第 2 项；共享契约 [identity-and-approval](contracts/identity-and-approval.md)（A1～A7、B1～B4 已确认） |
| 负责线 | 第 4 线（实现）；消费方：第 3 线 M4（业务写批准带真实操作者）、第 5 线 REQ-03 / 5.4（组织范围）、协作频道 |
| 上位文档 | [multi-agent-roles.md](multi-agent-roles.md)（角色协作设计）；[ai-desktop/DESIGN.md](ai-desktop/DESIGN.md) 第 5、6 节（A7 来源） |

## 1. 现状盘点（已实现 vs 缺口）

| 契约 | 现状 | 证据 |
|---|---|---|
| A1～A3（批准绑定操作者/参数版本/有效期、展示即批准、幂等一次） | **已实现** | C2 动作网关 `decided_by`、RT-ADAPPR-01～04、RT-WADES-09/10 |
| B2（批准记录批准人/时间/内容摘要） | **已实现** | 同上 |
| B3（同一模型两入口：OpsCase 卡 + Desktop 审批网关） | **已实现** | 决定 60；不合并 API |
| B4（夹具身份标明"测试身份"） | **部分**：桌面 ACL 夹具（alice/bob）经 `x-desktop-principal` 头进入；界面标注未全面覆盖 | desktop_acl.rs |
| A4（能力列表仅发现，服务端重验授权） | 已实现（World Adapter 第 3 节） | WA 设计 |
| A5（会话 agent 只观察/提案，不替代人批准） | 已实现 | WA 设计 |
| A6（生产写入前完成生产身份与角色映射） | 未实现（生产写入未开放，M4 前置） | WA M4 |
| **A7（查询/引用/通知/检索/执行按服务端认证身份与授权范围过滤；撤回后清理缓存与预览）** | **未实现**——现状只有任务证据 ACL 一个点状实例（desktop_acl），无统一身份层 | DESIGN 第 0.3 节「调用者身份认证未做」 |
| B1（人的凭证与 agent 隔离：HttpOnly cookie + Origin；agent 令牌不得作人的批准凭证） | **文档与夹具路径已声明**，实现未做 | 决定 D2 |

## 2. 范围

**做**：统一服务端身份层（Principal 抽象 + 会话解析 + 授权范围），A7 过滤在桌面读模型与执行入口落地，撤回后缓存/预览清理；B1 按已声明路径实现（浏览器会话凭证）。范围以契约已确认不变量为界。

**不做（明确出界）**：
- 真实登录的排期与选型（SSO/密码存储）——契约「待决定 1」明确本轮不排期，仅在 S4 预留接口位；选型需用户单独拍板。
- 生产身份与角色映射（A6）——生产写入未开放；M3 前再定。
- 组织范围的具体授权模型（第 5 线 REQ-03/5.4 的设计物；本方案只预留 scope 字段）。

## 3. 分期

| 期 | 内容 | 交付物 | 验收 |
|---|---|---|---|
| **S1 身份层地基** | `Principal { id, kind: fixture|real, display_name }` 服务端抽象；axum 中间件统一解析：真人经浏览器会话（HttpOnly cookie + Origin 校验，B1），夹具头 `x-desktop-principal` 仅在显式开启的测试模式生效（B4 测试身份标注保留）；现有 `principal_or_local` / desktop_acl 的取身份逻辑收敛到该层（行为兼容，测试不放松） | `server/src/identity.rs` + 中间件；RT-IDEN-01（夹具与真人解析）、RT-IDEN-02（生产模式不采信夹具头，落地口径见决定 [2026-12-03-identity-s1-fixture-header-untrusted](decisions/2026-12-03-identity-s1-fixture-header-untrusted.md)） | 既有 ACL/记忆作用域用例全绿（行为兼容） |
| **S2 授权范围与 A7 过滤** | `scopes` 契约化（read/approve/manage + 预留 org_scope 字段）；A7 过滤以一个通用策略入口落地：桌面读模型（会话、记忆、证据、任务）按 principal 过滤——desktop_acl 推广为通用 `authorize(principal, resource) -> Decision`；查询/引用/检索逐面接入。**实施口径（2026-12-03 用户批准）**：分两片——S2a 基建兼容片（`identity::Scope` + `authz::authorize` 入口，证据 get/revoke 接闸，零行为变化，RT-IDEN-03）→ S2b 过滤语义片（任务面归属随会话派生 JOIN `conversations.principal_id`、孤儿任务按 local、未授权读 404 不泄漏、approve 接 approve scope、events SSE 按会话归属过滤，RT-IDEN-10～） | 过滤中间件/查询参数注入；RT-IDEN-03（S2a 判定矩阵）；RT-IDEN-10～（逐面：未授权查询返回空/403/404 而非泄漏内容） | 契约 A7 上半（过滤）逐面用例 |
| **S3 撤回与清理** | 权限撤回（ACL revoke 已有）→ 证据预览与缓存失效：撤回事件挂现有事件总线，读模型侧失效缓存 | RT-IDEN-20（撤回后预览不可访问、缓存条目失效） | 契约 A7 下半（清理） |
| **S4 真实登录**（排期待契约「待决定 1」解除后单独立项） | 浏览器登录会话 → 真人 Principal（kind=real）；夹具身份迁移方案届时另定 | 登录端点 + 会话管理；A6 生产身份映射解锁 | 契约待决定 2 届时决策 |

## 4. 对其他线的解锁顺序

1. **S1+S2** → 解锁第 3 线 M4：业务写批准可绑定真实操作者（A6 前半：操作者身份存在），MOM 动作记录的 `decided_by` 从夹具名升级。
2. **S2**（org_scope 字段就位）→ 解锁第 5 线 REQ-03 / 5.4：组织范围读模型有了统一的过滤入口。
3. **S3** → A7 完整生效（通知/检索同样过滤）。
4. **S4**（另行立项）→ A6 生产写入前置完成。

各线在解锁前如需「身份形态」的应用层试验，一律用夹具身份并按 B4 标注「测试身份」，不得自建身份解析。

## 5. 风险与非目标

- **兼容风险**：现有 `x-desktop-principal` 测试口径被 S1 收敛后，各线在途测试不受影响（测试模式显式开启即兼容）；生产模式默认拒绝夹具头。
- **不做** SSO/密码学选型、组织授权模型设计、生产身份映射（各自出界，见第 2 节）。
- 不合并 Desktop 审批网关与 OpsCase 两入口（B3）。

## 6. 变更记录

| 日期 | 变化 | 关联 |
|---|---|---|
| 2026-11-27 | 方案稿新建（#397 第 2 交付物，待批准） | #397、identity-and-approval 契约 |
| 2026-12-03 | 用户批准；S1 落地（`identity.rs` + 中间件 + 取身份收敛，RT-IDEN-01/02）；「拒绝夹具头」落地口径定为**不采信**（UI 正常模式也发该头，403 会打断正常使用），见决定 [2026-12-03-identity-s1-fixture-header-untrusted](decisions/2026-12-03-identity-s1-fixture-header-untrusted.md)；依赖夹具头的既有测试显式开启 `test_fixtures`（断言不变） | #397、决定 2026-12-03-identity-s1-fixture-header-untrusted |
| 2026-12-04 | S1 随 PR #564 合并；S2 方案细化经用户批准（两片：S2a 基建兼容 / S2b 过滤语义；任务归属随会话派生、孤儿按 local、未授权读 404 不泄漏、approve 接 approve scope）；会话/历史面已被 #573（REQ-05）按同一口径先行覆盖，S2b 聚焦任务面与事件面 | #397、#564、#573 |
| 2026-12-05 | S2 兼容投影收口提前兑现：#656（#596 U-01）清种子后，ACL 端点 legacy 无头回退 `alice` 使正式环境看不到 local 授权的真实证据（#658）。修复：`acl_principal` Real 身份统一按 `local` 判断（`LEGACY_ACL_DEFAULT` 删除），与单人应用决定一致；RT-IDEN-03 Red→Green、EVSEED-03 授权主体随语义更新。原定 S2 收口项据此关闭 | #397、#656、#658 |
| 2026-12-04 | S2a 随 PR #591 交付（scopes 契约化 + authorize 入口 + 证据接闸，RT-IDEN-03）；S2b 落地（任务面 list/get/cancel/approve/review-verdict/aggregate 随会话派生归属 + events SSE 按会话归属过滤，RT-IDEN-10～14 Red→Green；事件流归属映射订阅时快照、fail-closed） | #397、#591 |
| 2026-12-04 | S2a/S2b 已合并（#591/#601）；S3 落地（撤回信号上事件总线 + `identity.evidence_revoked` 等三个埋点入 DESIGN 10.3「身份与授权」行，RT-IDEN-20：撤回后预览 403/列表消失/总线事件可观测；Red→Green 实录=摘除发事件后事件断言超时失败）。S3 合并后 #397 分期内仅剩 S4（真实登录，契约「待决定 1」解除后另立项） | #397、#591、#601 |

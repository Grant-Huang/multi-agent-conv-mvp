# S4a 实现：配对码换 HttpOnly 会话，批准类接口统一上闸（人凭证与 agent 隔离最小版）

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-05 |
| 来源 | 用户确认（2026-12-05：#742 方案稿经选项卡确认"批准，开实现"；两项设计选择——配对码、24 小时会话——同批拍板；上位决定 D-93 排期、D-97 引擎任务批准入覆盖面） |
| 状态 | 生效（实现 PR 随本记录提交；浏览器端解锁界面由第 1 线配合联调） |
| 影响范围 | `crates/server/src/human_session.rs`（新）、`lib.rs`（`api_with_gate`）、`main.rs`（重置子命令 + 外层闸）、`crates/runtime/src/config.rs`（`human_credential_allowed_origins`）、7 个既有服务器测试配置（补 `test_fixtures = true`）、契约 B1 状态、DESIGN 13.2.3 |
| 相关设计 | [identity-and-approval 契约](../contracts/identity-and-approval.md) B1/B5；[DESIGN 13.2.3](../DESIGN.md) S4a；决定 [2026-12-05-desk-modes-design-and-approval](2026-12-05-desk-modes-design-and-approval.md)（D-77、D-93）；[#742 方案与批准记录](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/742) |

**一句话结论**：批准类接口只认人的浏览器会话——配对码（12 字符、4-4-4 分组，服务端只存 argon2id 哈希、明码只在控制台显示一次）换 HttpOnly + SameSite=Strict 会话 cookie（24 小时滑动过期、重启全失效、内存会话），Origin 同源校验 + 登录指数退避限速；上闸清单单一权威 + 源码扫描守卫测试防漏；不改 acp.rs/util.rs、不设运行时关闭开关，回滚=revert。

## 落了什么

1. **上闸清单**（`GATED_ROUTES`，19+1 条，任务批准 / 人工验收 / Desktop 审批网关 6 端点 / MOM 案例批准 / World Adapter 执行与确认（含 D-97 的 `POST /api/tasks/{id}/approve` 与 mcpmes `{BACKEND}` 通配）/ AG.4 提案 apply / 准入 approve / 个人记忆确认）。守卫扫描还发现了方案清单之外的真实批准端点 `world/des/ops/approve-execute` 与 `memories/{id}/confirm`（B1"配置确认"），已并入清单——守卫机制首战即见效。
2. **门**（`HumanGate`）：哈希文件 `<db 同目录>/access_code.hash`（`gen=<代数>` + PHC，0600）；会话 token→(代数,过期) 只在内存；每次上闸请求比对文件代数号，`reset-access-code` 子进程换码后运行中服务的旧会话立即失效；连续 5 次登录失败指数退避（30s 起倍增、封顶 1h）。
3. **夹具兼容**（B4）：`test_fixtures = true` 直接放行；7 个既有服务器测试的配置构造补该开关（断言未动，见 PR 测试变更说明）。
4. **路由完整性守卫**（RT-IDAPPR-12）：源码扫描全部 `.route(…, post(…))`，按**路径段前缀**匹配批准类关键词，未上闸且未登记例外的即红；例外清单逐条写理由（故障注入端点、语音重置、准入生命周期、内省标注、夹具端点等，分别提请第 3、5 线复核）。

## 与方案稿的差异（均在批准范围内或更严）

| 差异 | 原因 |
|---|---|
| 配对码 8 位 → 12 位（60 位熵） | 离线爆破 argon2id 哈希从"边缘可行"降到不可行；输入负担不变 |
| 闸的实现：方案写 `gated_router()` 子路由 → 实现为**最终边界单一中间件** + 路径清单 | MOM / World Adapter 路由器状态类型各异、在 `main.rs` 合并，路径分类中间件同样"一处挂闸"，且覆盖 `main.rs` 合并的路由 |
| 会话 token 在内存以明文为键（方案写 sha256 后存） | 内存读取本就是出界残余风险；省一个依赖 |
| `.gitignore` 增加 `/crates/server/data/` | 重启类测试以默认相对 `db_path` 拉起服务进程，哈希文件落在 crate 目录（已加白名单） |

## 没选什么

| 做法 | 为什么没选 |
|---|---|
| 运行时关闭开关（如 `human_credential.enabled`） | 留开关=留绕过面；回滚=revert 整个 PR |
| 持久化会话表 | 落盘的可用 token 会被本机进程读到，违背 S4a 边界；重启重配对是可接受代价 |
| 改 acp.rs / util.rs 阻断子进程 | 隔离靠"凭证不进入 agent 可达面"（不进环境变量、不进工作区、不进日志），高风险文件零改动 |
| 每个批准端点各自调检查函数 | 靠人记得必然漏；单一中间件 + 源码守卫是结构性防漏 |

## 验证边界

- RT-IDAPPR-10～14 全 Green（含 Red 先行：闸不强制 / 登录不校验 / 守卫失效三桩各自产生业务断言失败，4/5 失败——RT-IDAPPR-14 夹具守卫闸前后都应通过）；模块单测（配对码格式、持久门换码、匹配）Green。
- 7 个既有测试目标（admission / agent_chat / agent_config / desktop_c2 / e2e / restart_semantics / review_verdict）补夹具开关后重跑全绿；全量自检（fmt / clippy / cargo test workspace 128 套件 / web 四项 / risk_classify / size / injection）已于 2026-12-05 在合并最新 master 后补跑通过，见 PR 验证证据。

## 影响与后续

- 第 1 线：正式解锁界面（替换 `/human-session` 占位页）与浏览器 E2E 联调；`web/src/api.ts` 对批准类 401 的处理（引导解锁）。
- 第 3 / 5 线：例外清单里的 `mom/reviews/{case_id}/decision`、`world/*-test/*`、`admission activate|contract|revoke` 是否随 S4a 上闸，各自复核后回 #742。
- 完整真实登录（S4）仍按契约第 5 节第 1 项待排期。

## 变更记录

- 2026-12-05：首版（方案批准与实现同日；RT-IDAPPR-10～14 Green）。
- 2026-12-05：合并最新 master 后补跑全量自检并修正两处 clippy（Result 大错误变体改 Option、let-else 改 `?`）；本记录补验证结论。

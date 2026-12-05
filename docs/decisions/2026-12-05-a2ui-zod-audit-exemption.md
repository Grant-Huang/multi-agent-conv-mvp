# 图表卡依赖的 zod 高危公告：先合并 #722，再给 CI 的依赖审计加有期限的豁免

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-05 |
| 来源 | 用户确认（2026-12-05 在对话里回复“选项1，先合并再加豁免”，所指为 [PR #722](https://github.com/Grant-Huang/multi-agent-conv-mvp/pull/722)“需要你决定”的三个选项中的第 1 个） |
| 状态 | 有效；豁免本身待落地（见“影响与后续”） |
| 影响范围 | 会话图表（[#603](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/603)，第 1 线）；CI 的 `security` 检查（`.github/workflows/ci.yml` 的“npm audit（生产依赖）”步骤，L3 路径） |
| 相关设计 | [决定 2026-12-04-view-card-g1-design](2026-12-04-view-card-g1-design.md)（依赖清单）；[决定 2026-12-04-a2ui-render-layer](2026-12-04-a2ui-render-layer.md)（D-45） |

**一句话结论**：接受 `@a2ui/react` 带来的 zod 3.x 高危公告 GHSA-mrhx-c7xc-m3w5 作为有期限的已知风险：先合并 #722，随后由有 `.github/**` 授权的人给依赖审计加针对该公告的临时豁免，等 A2UI 支持 zod 4 后撤销。

## 背景

- 图表卡的渲染层用 A2UI（D-45），依赖 `@a2ui/react` 与 `@a2ui/web_core` 0.17.0，二者要求 zod `^3.25.76`。
- CI 的 `security` 检查跑 `npm audit --omit=dev --audit-level=high`（`.github/workflows/ci.yml` 约 371 行），遇到高危就失败，且没有豁免机制。
- 术语：**GHSA** 是 GitHub 安全公告编号；**豁免**指审计时明确放过某一条公告，并写明理由和到期条件。

## 问题

#722 的 `security` 检查因 zod 公告失败，不合并就无法交付图表卡；改依赖或改 CI 都不在第 1 线可自行决定的范围内。

## 决策依据

1. 公告 [GHSA-mrhx-c7xc-m3w5](https://github.com/advisories/GHSA-mrhx-c7xc-m3w5)：校验超大的带约束集合时可耗尽内存，影响 zod `<4.6.6`；`npm view zod versions` 显示 3.x 没有修复版本（最新 3.x 为 3.26 canary），修复在 4.6.6 及以上。
2. 实测（#722 对话，2026-12-05）：用 `overrides` 把 zod 升到 4.6.7，`npm audit --omit=dev --audit-level=high` 清零、`tsc` 通过，但 `view-card.spec.ts` 中 E2E-VIEW-RENDER、-RENDER-DOC、-OFFLINE、-LOCAL 4 个用例失败（A2UI 在 zod 4 下无法真实渲染），降级用例仍通过。所以不能靠升级修复。
3. 攻击面（**推断**）：A2UI 只校验服务端 `build_view_card` 自己生成、不超过 64 KB 的编译消息，不校验外部输入；风险小，但仍是用户拍板的已知风险，不是“无风险”。
4. 用户在三个选项中选了第 1 个：① 先合并再加豁免；② 暂缓等 A2UI 支持 zod 4；③ 换掉 A2UI（推翻 D-45）。

## 定了什么

1. 允许合并 #722，即使 `security` 检查因该公告失败；合并仍需审查人批准（L2，审查人不能是作者）。
2. 随后给依赖审计加**只针对该公告**的豁免，不放宽整体的 `--audit-level=high`，不豁免其他公告。
3. 豁免写明理由，并设到期条件：`@a2ui/react` 发布支持 zod 4 的版本且 E2E-VIEW-* 在 zod 4 下通过时撤销豁免、升级依赖；另设日期上限 **2026-12-31**，到期前复查一次。
4. `@a2ui/react`、`@a2ui/web_core` 继续锁精确版本 0.17.0。

## 没选什么

- 暂缓 #722（选项 2）：图表卡 G1 停在半途，且没有 A2UI 何时支持 zod 4 的依据。
- 换掉 A2UI（选项 3）：推翻 D-45，重做编译层，代价大于一个小范围的已知风险。
- 在 #722 里自己改 `.github/**` 或降低整体审计等级：高风险路径，需先说明并经 CODEOWNERS 批准，且会放宽对其他公告的检查。

## 影响与后续

- 派工：[#723](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/723)请有 `.github/**` 授权的一方落地豁免并设到期复查。
- 第 1 线：到期条件满足时升级 A2UI / zod，并在本记录变更记录里补一行。
- 在豁免落地前，#722 的 `security` 检查会一直红，这是已知并被接受的状态。

## 出问题先看

- `cd web && npm audit --omit=dev --audit-level=high`；`npm ls zod`；E2E 用例 `web/e2e/view-card.spec.ts`。

## 变更记录

- 2026-12-05：新建。

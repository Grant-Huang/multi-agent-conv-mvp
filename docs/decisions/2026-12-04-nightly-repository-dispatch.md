# 夜间 E2E 准点触发改用 repository_dispatch

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-04 |
| 来源 | 用户确认（2026-12-04 回复“夜间测试按方案 A 处理”；方案 A 由助手 2026-11-27 提出） |
| 状态 | 部分生效：工作流改动随本 PR 合并后生效；定时任务改调新接口，须在本 PR 合并后进行 |
| 影响范围 | `.github/workflows/nightly-e2e.yml`；claude.ai 定时任务“夜间 E2E 准点触发（T3）”；GR-4 夜间全量 |
| 相关设计 | [fencing/NIGHTLY_DISPATCH_PLAN.md](../fencing/NIGHTLY_DISPATCH_PLAN.md) 第 1 节；[fencing/INTEGRATION_PIPELINE.md](../fencing/INTEGRATION_PIPELINE.md) 第 6.1 节时间表 |

**一句话结论**：`nightly-e2e.yml` 增加 `repository_dispatch`（只接受 `event_type = nightly-e2e`）入口，外部准点任务改调 `POST /repos/{owner}/{repo}/dispatches`，不再调 `workflow_dispatch`；cron 兜底和人工手动运行不变。

## 背景

- 夜间 E2E 设计为每天 08:23 UTC 由 claude.ai 定时任务主动触发，GitHub 自带 cron 只作兜底，因为 schedule 事件对本仓库常晚到 7～12 小时（NIGHTLY_DISPATCH_PLAN 第 1 节）。
- 定时任务通过 GitHub 接口调用 `workflow_dispatch`。

## 问题

1. 定时任务每次调 `workflow_dispatch` 都返回 `403 Resource not accessible by integration`，所以 11-27 起准点触发一次都没成功。此结论为助手 2026-11-27 在本会话观察到；同一个 403 也出现在“重跑失败作业”接口上。
2. 准点触发失败后只剩 cron 兜底。最近 5 次夜间运行（11-28～12-03）测的都是同一个旧提交 `2432e4b8`，而 master 已领先 53 个提交（证据见 #556 评论）。夜间结果因此不能反映当前 master。

## 决策依据

1. **代码事实**：`nightly-e2e.yml` 原来只有 `schedule` 和 `workflow_dispatch` 两个触发器，没有任何工作流监听 `repository_dispatch`。2026-12-04 在 `21c6aae9` 上执行 `grep -rn repository_dispatch .github/`，结果为空。
2. **实测**：2026-12-04 以本会话的 GitHub 身份调用 `POST /repos/Grant-Huang/multi-agent-conv-mvp/dispatches`，`event_type` 设为一个无人监听的探测值 `permission-probe-noop`，返回 `HTTP/1.1 204 No Content`。说明这个身份有权发 `repository_dispatch`。因为没有工作流监听该值，这次探测没有触发任何运行。
3. **外部资料**：GitHub 文档写明，`repository_dispatch` 只在默认分支上的工作流文件里生效，运行时的 `GITHUB_SHA` 为默认分支的最新提交（GitHub Docs「Events that trigger workflows → repository_dispatch」）。所以本改动合并进 master 之后才能触发。
4. **用户意见**：2026-12-04 用户回复“夜间测试按方案 A 处理”。2026-11-27 给出的三个方案是：
   - A：加 `repository_dispatch`；
   - B：用户自建个人令牌；
   - C：放弃准点触发。

## 定了什么

1. `nightly-e2e.yml` 的 `on:` 增加 `repository_dispatch: types: [nightly-e2e]`，其他步骤不变。
   - 第一步的 20 小时重复运行守卫对所有触发方式同样生效。
   - 失败开 Issue 的逻辑不按触发方式区分，所以新入口也会开 Issue。
2. `workflow_dispatch` 保留，给人在 Actions 页面手动运行；cron 兜底保留。
3. 本 PR 合并后，由产品意图审查会话把定时任务“夜间 E2E 准点触发（T3）”的提示词改为调用 `dispatches` 接口（`event_type = nightly-e2e`），并确认第一次准点运行确实创建。

## 简单设计

| 触发方式 | 谁触发 | 时间 | 变化 |
|---|---|---|---|
| `repository_dispatch`（`nightly-e2e`） | claude.ai 定时任务 | 08:23 UTC | 新增，作为主触发 |
| `schedule` | GitHub cron | 09:17 UTC（常晚到） | 不变，作为兜底 |
| `workflow_dispatch` | 人在 Actions 页面 | 随时 | 不变，不再供定时任务使用 |

## 没选什么

| 做法 | 为什么没选 |
|---|---|
| B：用户自建只含 Actions 读写的细粒度令牌 | 要定期轮换；与会话的 GitHub 代理是否冲突未验证；方案 A 不需要新凭据 |
| C：放弃准点触发，只靠 cron | cron 晚到 7～12 小时，基线 tag 和依赖夜间结果的评审都会延后 |
| 每小时 watchdog 工作流（NIGHTLY_DISPATCH_PLAN 的 B2） | 增加一个常驻工作流；在外部触发可用时没有必要 |

## 影响与后续

- 合并后：更新定时任务提示词，并在下一次 08:23 UTC 确认运行创建，事件类型为 `repository_dispatch`。
- 第 2 线（#556）：在最新 master 上重跑并分诊 #551～#556。旧提交问题是否因此消失，要看第一次准点运行测的提交是否为最新 master 才能确认（推断）。

## 出问题先看

- Actions 页面 nightly-e2e 运行列表里的事件类型和被测提交；
- 定时任务“夜间 E2E 准点触发（T3）”的最终回复：其中有接口返回码；
- 守卫步骤日志：命中守卫时本次直接成功退出。

## 变更记录

- 2026-12-04：新建。

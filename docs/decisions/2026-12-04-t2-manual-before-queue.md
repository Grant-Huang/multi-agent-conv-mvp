# 合并队列落地前，L2/L3 PR 合并前由第 2 线手动跑 T2 组合验证

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-04 |
| 来源 | 用户确认（2026-12-04，助手审查 #433、#434 后提出 A-5，用户回复“按建议，A-5 也跑”） |
| 状态 | 有效（过渡措施：#433 合并队列落地并接管 T2 触发后，改为“已取代”） |
| 影响范围 | L2、L3 PR 的合并流程；第 2 线；`.github/workflows/t2-integration.yml` 的使用方式（不改文件） |
| 相关设计 | [docs/fencing/INTEGRATION_PIPELINE.md](../fencing/INTEGRATION_PIPELINE.md) 第 3 节（L2、L3 合并前须通过 T2）、第 5 节（T2 定义）；[决定 2026-11-27-unattended-merge-and-tool-gates](2026-11-27-unattended-merge-and-tool-gates.md) |

**一句话结论**：在合并队列（#433）做好之前，每个 L2、L3 PR 请用户合并之前，由第 2 线手动触发一次 T2 组合验证，把结果贴在 PR 上；T2 没跑或没过的，不提醒合并。

## 背景

- **T2 组合验证**：把 PR 合到最新 master 上，跑 workspace 全量测试和 web 构建；L2、L3 再加跑浏览器 E2E。目的是发现“每个 PR 各自都绿，合到一起就红”的问题（`INTEGRATION_PIPELINE.md` 第 5 节）。
- 工作流 `t2-integration.yml` 已于 2026-11-27 随 #546 合进 master，只能手动触发，设计上由合并队列在合并前触发。
- `INTEGRATION_PIPELINE.md` 第 3 节已规定 L2、L3 合并前须通过 T2。

## 问题

合并队列（#433）至今没有交付，因此没有人触发 T2。从 2026-11-27 合并 #546 至 2026-12-04，T2 工作流的运行次数为 0，这期间合并的 L2、L3 PR 都没有做组合验证。同期夜间测试每次都失败，其中 2026-11-27 有 20 条系统性回归，正是组合问题（#544）。

## 决策依据

1. 用户 2026-12-04 回复“按建议，A-5 也跑”。
2. 运行记录：`GET /repos/Grant-Huang/multi-agent-conv-mvp/actions/workflows/t2-integration.yml/runs` 返回 `total_count=0`（2026-12-04 查询）。
3. 夜间测试最近 6 次全部失败（2026-11-28 至 2026-12-04），见 #595 及 #551～#556。

## 定了什么

1. 适用范围：风险等级（以 CI `change-policy` 为准）为 L2、L3 的 PR。L0、L1 不要求。
2. 触发时机：PR 非草稿、CI 全绿、准备请用户合并之前。由第 2 线在交互会话里触发：
   `gh workflow run t2-integration.yml -f pr=<编号> -f with_e2e=true`
   无人值守的定时任务不触发（遵守决定 2026-11-27-unattended-merge-and-tool-gates）。
3. 结果处理：
   - 工作流会把结果贴回 PR。第 2 线在 #490 状态板记一行：PR、运行链接、结果。
   - 通过的，提醒用户合并。
   - 失败的，通知作者所在线，按失败原因归属处理，不提醒合并。
4. PR 合并前 master 又有更新、PR 落后主干的，先按 `AGENTS.md`「合并与冲突」把 master 合进来，再重跑 T2。
5. 合并 L2、L3 PR 前，先看 PR 上有没有 T2 通过的记录。L2 由审查会话核实后合并，L3 由用户合并（[决定 2026-12-04-review-session-merges-l0-l2](2026-12-04-review-session-merges-l0-l2.md)）。
6. #433 合并队列落地后，由队列自动触发 T2，本决定改为“已取代”。
7. **审查会话本地执行（用户 2026-12-04 选 D-34 方案 A）**：截至 2026-12-04 16:19Z，第 2 线一次也没有触发 T2，工作流运行次数仍为 0，4 个 L2 PR 因此卡住。从现在起，L2 的 T2 也可以由产品意图审查会话在自己的容器里执行等价验证。步骤与 `t2-integration.yml` 一致：
   - 检出 PR 头提交，机械合入最新 master，有冲突即判失败；
   - `cargo test --locked --workspace`（工作流用 nextest，测试集合相同）；
   - `cargo test --locked --doc`；
   - `web` 下 `npm ci && npm run build`；
   - 浏览器 E2E：`npm run verify`。

   结果贴在 PR 上，写明头提交、合入的 master 提交和各步真实输出。E2E 失败时，要在 master 上单独重跑失败的用例：master 上也失败的，算基线问题，不算本 PR 的；只在合入本 PR 后失败的，判 T2 不通过。第 2 线触发的工作流结果同样有效。

## 没选什么

| 做法 | 为什么没选 |
|---|---|
| 等合并队列做好再跑 T2 | #433 已超时 7 天，期间合并的 L2、L3 继续没有组合验证 |
| 每个 PR 都跑 T2（含 L0、L1） | 等待时间和 CI 用量都翻倍；第 3 节只要求 L2、L3 |
| 由无人值守定时任务自动触发 | 违反决定 2026-11-27-unattended-merge-and-tool-gates（无人值守不执行 `gh api` 等写操作） |

## 影响与后续

- 第 2 线：执行第 2～4 条；在 #434、#490 记录。
- 各线：L2、L3 PR 合并前多等一次 T2（约 15 分钟以内，见 `INTEGRATION_PIPELINE.md` 第 5 节的预算）。
- #433 的验收标准已同步加上“L2/L3 提醒合并前已触发 T2”。

## 出问题先看

- L2、L3 PR 合并后夜间测试变红：查该 PR 上有没有 T2 通过的记录，再看 #490 的对应行。
- T2 一直排队或超时：看 `t2-integration.yml` 的运行记录和 runner 状态。

## 变更记录

- 2026-12-04：新建。
- 2026-12-04：加第 7 条，审查会话可在本地执行等价 T2（用户选 D-34 方案 A）。

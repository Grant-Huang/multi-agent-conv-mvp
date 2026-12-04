# #544 本线域 11 例夜间回归修复证据（第 3 线，2026-12-03）

Issue：#544（11-27 nightly run 46053989040，20 failed / 99 passed）。本 PR 修复其中第 3 线域 11 例；其余 9 例（intro/desktop/experience/features/layout）按 #544 分诊归第 1/5 线，机制线索已附 issue 评论。

## 根因（四个相互独立的测试面回归，全部源于 11-26 下午合入的第 1 线 UX/加固 PR）

| # | 肇事提交 | 机制 | 受害用例 |
|---|---|---|---|
| 1 | `36be3eb`（PR #406） | 批准按钮文案 `批准` → `批准（方案修订 N）`，spec 仍用 `{ name: '批准', exact: true }` 全等匹配 | OPSAPPROVE / OPSAUTOEXEC / OPSEXPIRE / DESOPS / DESLOOP / WALOOP |
| 2 | `36be3eb`（PR #406） | ①案例卡 testid `ops-summary` 与汇总卡消息（ChatView `ops_summary` 类型）撞名，OPSNOISE strict mode 命中 11 元素；②卡面摘要改版丢失「执行受阻 / 批准已过期」回显（#340 INTENT-027 验收要求卡上可见） | OPSNOISE / OPSEXPIRE（后续暴露） |
| 3 | `faa5b7b`（PR #415） | 字符图标「←」换 SVG，按钮 accessible name 丢 `←`，`← 返回桌面` 选择器失配 | WAOBS / WABIND |
| 4 | `4b304ed`（PR #365 收口） | `fixture/reset` 移入 `test_fixtures` 门内；ops.spec 自建 18791 实例未配 `[desktop] test_fixtures=true` → 404 | ADREAD |

DESPAUSE：`/等待仿真|已下发/` 断言的是 #406 已移除的原始摘要展示（INTENT-028：摘要只保留阶段前缀）。改断卡面阶段「待批准」+ 非失败文案；暂停态的可见信号链 = `run-status=paused`（既有断言保留）→ 卡面待批准 → 无失败文案。

## 定位过程

- 复现：worktree @ `b57fc80`（nightly 提交），本线域 5 个 spec `--workers=1`：**11 failed / 14 passed，与 nightly 足迹一致，确定性失败**。
- bisect：`git bisect start --first-parent 24d247af 664e330`，判据 = OPSAPPROVE 单例（判据脚本复刻 CI 构建：两 bin + web dist；`unset GIT_*` 防环境泄漏 + 前后 `git status` 校验）→ **first bad commit = `36be3eb`（Merge PR #406）**。
- 逐用例现场（error-context aria 快照）：卡面实际渲染 `批准（方案修订 1）`；`返回桌面` 按钮名无 `←`；ADREAD 卡 UI 正常但 fixture/reset 404。

## Red→Green

Red（修复前，origin/master @ `e3e392b`，同一套命令）：

```
11 failed
  des-experiment.spec.ts:77 DESOPS / :99 DESPAUSE / :142 DESLOOP
  mom-workbench.spec.ts:38 WABIND
  ops.spec.ts:190 OPSNOISE / :212 OPSAPPROVE / :233 OPSAUTOEXEC / :257 OPSEXPIRE / :297 ADREAD
  wa-des-remote.spec.ts:105 WAOBS
  wa-des-write.spec.ts:261 WALOOP
14 passed (4.8m)
```

Green（修复后，同命令）：

```
  25 passed (53.9s)
```

（中途单验 OPSEXPIRE 卡面回显：`npx playwright test e2e/ops.spec.ts -g "E2E-OPSEXPIRE|E2E-OPSAUTOEXEC" --workers=1` → 2 passed (9.3s)。）

## 修复内容

- 5 个 spec 的选择器/断言跟进已批准的 UI 变更：批准按钮改 `/^批准（方案修订/`（13 处）；`← 返回桌面` → `返回桌面`（2 处）；DESPAUSE 卡面断言如上；ops.spec 18791 实例补 `[desktop] test_fixtures=true`。
- `OpsCards.tsx`（产品代码，2 处小改）：①案例卡 hint testid `ops-summary` → `ops-stage-note`（消除与汇总卡消息的撞名，保留可断言钩子）；②按标记回显引擎推导的受阻/过期提示（`（执行受阻：…）` / `批准已过期，需重新批准`），满足 #340「卡上受阻提示」验收，不整段重显摘要原文。

## 波及面核查

- 其余引用「返回桌面」的 spec（experience/desktop/layout-chu7/ux05-actions）均无 `←` 前缀，与现 UI 一致，不受影响。
- `npm run typecheck` ✓；`npm test` 15 files / 51 tests ✓；`npm run test:map`（34 features / 120 cases）✓；`npm run build` ✓。

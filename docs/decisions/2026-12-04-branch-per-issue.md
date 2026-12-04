# 一张单一个分支：推送前拦截推错分支与复用已合并分支（D-65·1～·4）

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-04 |
| 来源 | 用户确认（2026-12-04 对话）：<br>• 用户提问“有时候开发 agent 会提交到错误的分支，怎么解决？”，并举第 3 线（实为第 4 线 M2）推错分支的例子；<br>• 用户回复“D-65 按建议，出方案”，随后“D-65 按补充后的方案批准”；<br>• 合并后发现定时任务尚未安装、各线是手动会话，用户回复“D-70 按建议”“D-71 按建议”，并说明“cursor 跑的是 2 线、10 线，codex 跑 7 线”；随后确认“Cursor 在本机跑，D-72 按建议”；各线执行时发现主目录共用、仓库级 `core.hooksPath` 已被 Cursor 使用，用户让各线按 D-73 改正做法执行（第 6 线 2026-12-04 验证通过） |
| 状态 | 有效。`AGENTS.md`、`.github/workflows/ci.yml`、`tools/ci/` 的高风险改动随同一 PR 入库，合并须 CODEOWNERS 批准 |
| 影响范围 | 第 1～6 线的分支用法；`scripts/lines/`（line-tick.sh、hooks/pre-push、README）；CI `change-policy` 作业；派工巡检 |
| 相关设计 | [决定 2026-11-25-dispatch-to-workstreams](2026-11-25-dispatch-to-workstreams.md)；[决定 2026-12-04-line0-bridge-split](2026-12-04-line0-bridge-split.md)；`scripts/lines/README.md` 第 2 节 |

**一句话结论**：
- 每张单从最新 `origin/master` 新建一个分支 `line<N>/<单号>-<短名>`，PR 合并或关闭后不再复用。
- 定时任务驱动的会话推送前由 git 钩子检查：不推 master、不推别的线的分支、不往已合并的分支追加。
- CI 对“分支线号与标题不一致”只警告；巡检查已合并分支上的孤立提交。

## 背景

- 第 4 线把 M2 的提交推到了已经合并的 `cursor/line4-issue590-m1` 分支（M1 的 PR #663 已合并）。已合并的分支不会再产生 PR，这些提交在 GitHub 上没人看得见。他们发现后切新分支重推，开了 #692。
- `scripts/lines/README.md` 第 2 节原来教每条线建一个长期分支（`git worktree add ... -b line3-work`），`line-tick.sh` 的提示词第 1 步写“把 origin/master 合进你当前的工作分支”。两处都默认“一条线一个长期分支”，会话醒来后在哪个分支上就在哪个分支上提交。

## 问题

1. 提交落在已合并的分支上：不产生新 PR，改动悄悄丢失。
2. 提交落在 master、别的线或别人 PR 的分支上：要么被分支保护拒绝浪费一轮，要么混进不相关的 PR。
3. 规则只写在文档里，无人值守的会话不一定照做，需要机器检查。

## 决策依据

1. 用户 2026-12-04 的原话（见“来源”）。
2. 事实：PR #663 已合并后，第 4 线 M2 提交推到同一分支；改开 #692（用户转述的研发线会话输出：“推错了分支（M2 落在已合并的 m1 分支上，不会产生新 PR）。切新分支重推：Created PR #692”）。
3. 代码事实：`scripts/lines/README.md` 原第 2 节 `-b line3-work`；`scripts/lines/line-tick.sh` 原提示词第 1 步“合进你当前的工作分支”。
4. 本仓库用合并提交（merge commit）合 PR，所以“远端分支最新提交已是 `origin/master` 的祖先”可以只用本地 git 判断 PR 已合并，不必调用 GitHub 接口（推断：若改用 squash 合并，此判断失效，需改为查 PR 状态）。

## 定了什么

| 编号 | 决定 |
|---|---|
| D-65·1 | **一张单一个分支**：从最新 `origin/master` 新建，命名 `line<N>/<Issue号>-<短名>`；平台强制前缀的写 `<前缀>/line<N>-<Issue号>-<短名>`。只在本单分支提交；一个分支只对应一个开着的 PR；PR 合并或关闭后不再复用。第 0 线分支由运行平台指定不受此限；第 7 线按 MOM-MCP 仓库规则。写入 `AGENTS.md`「跨线分工」 |
| D-65·2 | `line-tick.sh` 启动会话前 `export LINE_N`；提示词第 4 步要求动手前先确认或新建本单分支，已合并或关闭的新建分支。README 第 2 节改为 `--detach` 建工作目录，不再建长期分支 |
| D-65·3 | 机器检查：<br>• `scripts/lines/hooks/pre-push`（只在设了 `LINE_N` 时生效）拒绝推 master/main、拒绝分支名不含 `line<N>` 加分隔符的推送、拒绝往最新提交已在 `origin/master` 里的远端分支追加；删除远端分支放行。安装方式见 D-73（只装在本线工作目录），`settings.json` 的 deny 加 `git push --no-verify*`。<br>• CI `change-policy` 新增“分支与线号核对”，分支线号与标题“[第N线]”不一致时只警告（`tools/ci/branch_line_check.py`） |
| D-65·4 | 派工巡检增加一项：最近合并的 PR，其分支在合并后又有新提交、且没有新 PR 的，在原派工单留言提醒 |
| D-70 | **手动会话也受推送前检查**：定时任务（D-41）尚未安装，各线目前是手动打开的会话，不经 `line-tick.sh`，没有 `LINE_N`。改为在用 Claude Code 的线（第 1、3、4、5、6 线）的目录里，在 `.claude/settings.local.json`（已被 `.gitignore` 忽略）写 `"env": {"LINE_N": "<线号>"}`。（D-73 起改为可选：线号统一记在本线目录的 `agentnexus.line`。）依据：Claude Code 官方 [settings-reference 的 env 条目](https://code.claude.com/docs/en/settings-reference)，原文 “Set environment variables for every session and for the subprocesses Claude Code starts from it”，目录受信任后生效、保存修改后运行中的会话也会更新 |
| D-71 | D-70 写入 `scripts/lines/README.md` 第 2 节，新建线目录照做。第 7 线用 Codex，在 MOM-MCP 仓库，按该仓规则 |
| D-72 | **Cursor 线也受检查**：第 2、10 线在本机 Cursor 里跑，不读 Claude Code 设置。推送前检查在 `LINE_N` 为空时改读 git 设置 `agentnexus.line`；这两条线的目录执行 `git config extensions.worktreeConfig true` 与 `git config --worktree agentnexus.line <线号>`，只影响该工作目录。环境变量优先。依据：[git-config](https://git-scm.com/docs/git-config) 的 `--worktree` 选项与 [git-worktree](https://git-scm.com/docs/git-worktree) 的 CONFIGURATION FILE 一节；测试见 `pre-push.test.sh` 第 7、8 段（含“主工作目录不受影响”） |
| D-73 | **每条线一个独立目录，检查只装在本线目录**：<br>• 事实：第 3～6 线原本共用主目录，一个会话切分支时另一个的暂存改动落到别人分支上；仓库级 `core.hooksPath` 已被 Cursor 使用（指向 Cursor 的钩子目录）；主仓库曾被改成 `core.bare = true`（原因未查明），导致主目录的 git 命令失败。<br>• 做法：先确认 `core.bare` 为 false；`git worktree add --detach ~/lines/line<N> origin/master`；在该目录执行 `git config extensions.worktreeConfig true`、`git config --worktree core.hooksPath scripts/lines/hooks`、`git config --worktree agentnexus.line <N>`。仓库级设置保持原样（Cursor 的钩子）。<br>• 验证：第 6 线 2026-12-04 实测，仓库级仍为 Cursor 路径（`.git/config`），线目录为 `scripts/lines/hooks`（`config.worktree`）；推 master 被拒（退出码 1）、推 `line6/` 放行、推 `line5/` 被拒。<br>• 影响：第 2、10 线（Cursor）仍用仓库级 Cursor 钩子，D-72 的读设置对它们暂不生效，靠 CI 警告与巡检兜底 |

## 简单设计

- 钩子输入是 git 传给 pre-push 的每行 `<本地引用> <本地提交> <远端引用> <远端提交>`。判断顺序：未设 `LINE_N` 放行 → 本地提交全 0（删除）放行 → master/main 拒绝 → 正则 `(^|/)line<N>[/-]` 不匹配拒绝 → 远端提交非 0、本地有该对象、且是 `refs/remotes/<远端>/master` 的祖先则拒绝。拒绝信息都写明正确格式。钩子只读 git 状态，不常驻、不联网。
- CI 核对：分支正则 `(?:^|/)line(\d+)(?:[/-]|$)`，标题正则 `\[第(\d+)线\]`；任一缺失跳过；异常也返回 0，不影响门禁。

## 没选什么

1. **CI 立即硬拦截分支与标题不一致**：先警告，观察两周误报（如跨线配合的 PR）再定是否升级。
2. **把各线现有分支改名**：要强推或删分支，违反“不强推、不动别人的分支”；旧分支随 PR 合并自然淘汰。
3. **钩子调用 GitHub 接口查 PR 状态**：多一个网络依赖和凭据，本地祖先判断已覆盖本仓库的合并方式。

## 影响与后续

- 各线按 D-73 建独立目录并只在本线目录安装检查（README 第 2 节）；定时任务（D-41）安装时同步最新 `scripts/lines/`。
- 合并后在 #674 播报。
- 第 0 线更新派工巡检（D-65·4）。

## 出问题先看

- 钩子误拦：看 stderr 的“推送前检查（第N线）”提示；`LINE_N` 是否被意外继承到手动终端；`git config --show-origin --get agentnexus.line` 看线号设在哪个文件（应在 `config.worktree`，不应在共用的 `config`）。
- 往已合并分支追加没被拦：本线目录是否装了钩子（`git config --show-origin core.hooksPath` 应指向 `config.worktree`）；本地 `origin/master` 是否已 fetch；合并方式是否改成了 squash。
- 测试：`bash scripts/lines/hooks/pre-push.test.sh`、`bash scripts/lines/line-tick.test.sh`、`cd tools/ci && python3 -m pytest -q tests/test_branch_line_check.py`。

## 变更记录

- 2026-12-04：创建。
- 2026-12-04：补 D-70、D-71（手动会话经 `settings.local.json` 设 `LINE_N`）。
- 2026-12-04：补 D-72（推送前检查在没有 `LINE_N` 时读 `agentnexus.line`）。
- 2026-12-04：补 D-73（每线独立目录、检查只装在本线目录；更正此前仓库级安装命令）。

#!/usr/bin/env bash
# scripts/lines/hooks/pre-push 的自测：在临时目录里建一个裸仓库当远端，不联网。
# 运行：bash scripts/lines/hooks/pre-push.test.sh
# 覆盖（决定 2026-12-04-branch-per-issue，D-65·3）：
#   设了 LINE_N 时：推 master/main 被拒；推别的线的分支被拒；推本线分支放行；
#   带平台前缀的本线分支放行；删除远端分支放行；往已合并进 master 的分支追加提交被拒。
#   没设 LINE_N 时：一律放行（不影响用户自己手动推送）。
#   D-72：没设 LINE_N 时改读本工作目录的 git 设置 agentnexus.line（给 Cursor 等不经 Claude Code 的线用）；
#   环境变量优先；用 git config --worktree 设置时只影响该工作目录。
set -uo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
HOOK="$HERE/pre-push"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
FAILS=0

check() { # check <说明> <命令...>
  local desc="$1"; shift
  if "$@"; then echo "ok   - $desc"; else echo "FAIL - $desc"; FAILS=$((FAILS + 1)); fi
}

# 在本地仓库里用真实 git push 走一遍钩子；返回 push 的退出码
G() { git -C "$WORK/local" "$@"; }
push_ok()   { G push -q origin "$@" >"$WORK/push.log" 2>&1; }

git init -q --bare "$WORK/remote.git"
git init -q -b master "$WORK/local"
G config user.email t@example.com; G config user.name t
G config core.hooksPath "$HERE"
G remote add origin "$WORK/remote.git"
echo a > "$WORK/local/a"; G add a; G commit -q -m init
LINE_N= push_ok master:master   # 准备远端主干（不设 LINE_N，放行）

export LINE_N=3

# 1. 推主干被拒
echo b > "$WORK/local/b"; G add b; G commit -q -m b
check "LINE_N=3 推 master 被拒" bash -c "! git -C '$WORK/local' push -q origin HEAD:master 2>/dev/null"
check "LINE_N=3 推 main 被拒" bash -c "! git -C '$WORK/local' push -q origin HEAD:main 2>/dev/null"
check "被拒时说明原因" bash -c "git -C '$WORK/local' push origin HEAD:master 2>&1 | grep -q 'line3/'"

# 2. 别的线的分支被拒，本线分支放行，平台前缀的本线分支放行
check "推别的线的分支 line2/10-x 被拒" bash -c "! git -C '$WORK/local' push -q origin HEAD:refs/heads/line2/10-x 2>/dev/null"
check "推不带线号的分支 feature-x 被拒" bash -c "! git -C '$WORK/local' push -q origin HEAD:refs/heads/feature-x 2>/dev/null"
check "推本线分支 line3/684-x 放行" push_ok HEAD:refs/heads/line3/684-x
check "推平台前缀的本线分支 cursor/line3-684-y 放行" push_ok HEAD:refs/heads/cursor/line3-684-y
check "line30 不算第 3 线（cursor/line30-1-z 被拒）" bash -c "! git -C '$WORK/local' push -q origin HEAD:refs/heads/cursor/line30-1-z 2>/dev/null"

# 3. 删除远端分支放行
check "删除本线远端分支放行" push_ok --delete line3/684-x

# 4. 往已合并进 master 的分支追加提交被拒（#663→#692 的情形）
G switch -q -c line3/590-m1 master
echo m1 > "$WORK/local/m1"; G add m1; G commit -q -m m1
push_ok HEAD:refs/heads/line3/590-m1
G switch -q master; G merge -q --no-ff -m "Merge pull request #1" line3/590-m1
LINE_N= push_ok master:master   # 用户合并 PR（模拟），远端主干包含 m1
G fetch -q origin
G switch -q line3/590-m1
echo m2 > "$WORK/local/m2"; G add m2; G commit -q -m m2
check "往已合并分支追加提交被拒" bash -c "! git -C '$WORK/local' push -q origin HEAD:refs/heads/line3/590-m1 2>/dev/null"
check "被拒时提示新建分支" bash -c "git -C '$WORK/local' push origin HEAD:refs/heads/line3/590-m1 2>&1 | grep -q '已合并'"
check "同样的提交推到新分支 line3/590-m2 放行" push_ok HEAD:refs/heads/line3/590-m2

# 5. 未合并的本线分支可以继续追加
echo m3 > "$WORK/local/m3"; G add m3; G commit -q -m m3
check "往未合并的本线分支追加提交放行" push_ok HEAD:refs/heads/line3/590-m2

# 6. 不设 LINE_N：一律放行
check "不设 LINE_N 时推 feature-x 放行" bash -c "LINE_N= git -C '$WORK/local' push -q origin HEAD:refs/heads/feature-x 2>/dev/null"

# 7. D-72：没设 LINE_N 时读 git 设置 agentnexus.line
# 回到 master 并新提交一次，保证推 master 是快进（被拒只能来自钩子，而不是 git 的非快进检查）
G switch -q master; echo c > "$WORK/local/c"; G add c; G commit -q -m c
G config agentnexus.line 3
check "设置 agentnexus.line=3 后推 master 被拒" bash -c "unset LINE_N; ! git -C '$WORK/local' push -q origin HEAD:master 2>/dev/null"
check "设置 agentnexus.line=3 后推 line2/11-x 被拒" bash -c "unset LINE_N; ! git -C '$WORK/local' push -q origin HEAD:refs/heads/line2/11-x 2>/dev/null"
check "设置 agentnexus.line=3 后推 line3/700-x 放行" bash -c "unset LINE_N; git -C '$WORK/local' push -q origin HEAD:refs/heads/line3/700-x 2>/dev/null"
check "环境变量优先：LINE_N=2 时推 line2/12-x 放行" bash -c "LINE_N=2 git -C '$WORK/local' push -q origin HEAD:refs/heads/line2/12-x 2>/dev/null"
G config agentnexus.line abc
check "agentnexus.line 不是数字时不检查（放行）" bash -c "unset LINE_N; git -C '$WORK/local' push -q origin HEAD:refs/heads/feature-y 2>/dev/null"
G config --unset agentnexus.line

# 8. D-72：用 --worktree 设置只影响该工作目录，其他工作目录不受影响
G config extensions.worktreeConfig true
G worktree add -q --detach "$WORK/wt-line2" master
git -C "$WORK/wt-line2" config --worktree agentnexus.line 2
check "line2 工作目录推 feature-z 被拒" bash -c "unset LINE_N; ! git -C '$WORK/wt-line2' push -q origin HEAD:refs/heads/feature-z 2>/dev/null"
check "line2 工作目录推 line2/13-x 放行" bash -c "unset LINE_N; git -C '$WORK/wt-line2' push -q origin HEAD:refs/heads/line2/13-x 2>/dev/null"
check "主工作目录不受 line2 设置影响（推 feature-w 放行）" bash -c "unset LINE_N; git -C '$WORK/local' push -q origin HEAD:refs/heads/feature-w 2>/dev/null"

echo "失败 $FAILS 项"
exit $(( FAILS > 0 ))

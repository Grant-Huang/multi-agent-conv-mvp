#!/usr/bin/env bash
# 合并队列一轮（#433）。
#
# 分类开着的 PR，把状态写到长期开放的 Issue，该提醒的 PR 留言一次，
# 检查已通过的触发已有的组合验证工作流。
#
# 不做的事：
# - 不执行 gh pr merge，不调用 gh api（决策 2026-11-27-unattended-merge-and-tool-gates）；
# - 不推送别人的分支。落后或冲突只请作者线自己把主干合进来。
#
# 用法：
#   scripts/lines/merge-queue.sh              # 真正留言、触发
#   MERGE_QUEUE_FIXTURE=prs.json scripts/lines/merge-queue.sh
#                                             # 只打印分类，不调用 gh
#
# 超时与清理：分类本身应在几分钟内结束。git fetch 每个 PR 一次。
# 临时目录在退出时删除。组合验证工作流自己有 90 分钟上限，本脚本不等它跑完。
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
cd "$ROOT"
ISSUE="${MERGE_QUEUE_ISSUE:-490}"

if [ -n "${MERGE_QUEUE_FIXTURE:-}" ]; then
  python3 "$HERE/merge_queue.py" "$MERGE_QUEUE_FIXTURE"
  exit 0
fi

workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

git fetch --quiet origin master
gh pr list --state open --limit 100 \
  --json number,title,isDraft,baseRefName,mergeStateStatus,reviewDecision,statusCheckRollup,labels,url,headRefName,headRefOid \
  > "$workdir/prs.json"

python3 - "$workdir" "$HERE" << 'PY'
import json
import subprocess
import sys
from pathlib import Path

workdir = Path(sys.argv[1])
sys.path.insert(0, sys.argv[2])
import merge_queue

prs = json.loads((workdir / "prs.json").read_text(encoding="utf-8"))
for pr in prs:
    if pr.get("isDraft") or pr.get("baseRefName") != "master":
        continue
    ref = pr.get("headRefName") or ""
    if not ref:
        continue
    fetched = subprocess.run(
        ["git", "fetch", "--quiet", "origin", ref],
        check=False,
    )
    if fetched.returncode != 0:
        continue
    risk_path = workdir / "risk.json"
    ranked = subprocess.run(
        [
            "python3", "tools/ci/risk_classify.py",
            "--base", "origin/master", "--head", "FETCH_HEAD",
            "--json-out", str(risk_path),
        ],
        check=False,
    )
    if ranked.returncode == 0 and risk_path.exists():
        pr["level"] = json.loads(risk_path.read_text(encoding="utf-8")).get("level", "")
(workdir / "plan.json").write_text(
    json.dumps(merge_queue.plan(prs), ensure_ascii=False, indent=2),
    encoding="utf-8",
)
PY

plan="$workdir/plan.json"
body="$(jq -r .issue_body "$plan")"
last="$(gh issue view "$ISSUE" --json comments \
  --jq '[.comments[].body | select(contains("merge-queue-snapshot"))][-1] // ""')"
if [ "$last" != "$body" ]; then
  gh issue comment "$ISSUE" --body "$body"
fi

jq -c '.pr_comments[]?' "$plan" | while IFS= read -r row; do
  number="$(jq -r .number <<< "$row")"
  marker="$(jq -r .marker <<< "$row")"
  text="$(jq -r .body <<< "$row")"
  if gh pr view "$number" --json comments --jq '.comments[].body' | grep -F -q "$marker"; then
    continue
  fi
  gh pr comment "$number" --body "$text"
done

jq -c '.triggers[]?' "$plan" | while IFS= read -r row; do
  number="$(jq -r .number <<< "$row")"
  marker="$(jq -r .marker <<< "$row")"
  text="$(jq -r .body <<< "$row")"
  fallback="$(jq -r .fallback_body <<< "$row")"
  e2e="$(jq -r '.with_e2e | if . then "true" else "false" end' <<< "$row")"
  existing="$(gh pr view "$number" --json comments --jq '.comments[].body')"
  if printf '%s\n' "$existing" | grep -F -q "$marker"; then
    continue
  fi
  if gh workflow run t2-integration.yml -f "pr=$number" -f "with_e2e=$e2e"; then
    gh pr comment "$number" --body "$text"
  elif ! printf '%s\n' "$existing" | grep -F -q "merge-queue:t2-needed"; then
    gh pr comment "$number" --body "$fallback"
  fi
done

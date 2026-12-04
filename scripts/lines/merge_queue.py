#!/usr/bin/env python3
"""合并队列分类（#433）。

只做三件事：把开着的 PR 分成状态、写出要留的言、标出该触发的组合验证。
不合并，不推送别人的分支，不调用会改 PR 的接口。落后或冲突时请作者线自己处理。

人工合并的口径见 docs/decisions/2026-11-27-unattended-merge-and-tool-gates.md。
组合验证工作流是 .github/workflows/t2-integration.yml。
"""
from __future__ import annotations

import json
import sys
from typing import Any


def _labels(pr: dict[str, Any]) -> list[str]:
    names: list[str] = []
    for label in pr.get("labels") or []:
        if isinstance(label, str):
            names.append(label)
        elif isinstance(label, dict) and label.get("name"):
            names.append(str(label["name"]))
    return names


def _checks(pr: dict[str, Any]) -> str:
    """返回 green / red / pending。没有检查项时当作还没跑完。"""
    rollup = pr.get("statusCheckRollup")
    if not rollup:
        return "pending"
    pending = False
    for item in rollup:
        if not isinstance(item, dict):
            pending = True
            continue
        status = str(item.get("status") or "").upper()
        conclusion = str(item.get("conclusion") or "").upper()
        if status and status != "COMPLETED":
            pending = True
            continue
        if conclusion in ("SUCCESS", "SKIPPED", "NEUTRAL"):
            continue
        if conclusion in ("FAILURE", "CANCELLED", "TIMED_OUT", "ACTION_REQUIRED"):
            return "red"
        pending = True
    return "pending" if pending else "green"


def _line(title: str) -> str:
    for digit in "123456":
        if f"第{digit}线" in title:
            return f"第{digit}线"
    return "未标明"


def plan(prs: list[dict[str, Any]]) -> dict[str, Any]:
    """把 PR 列表变成状态表、PR 留言和组合验证触发。"""
    rows: list[dict[str, Any]] = []
    comments: list[dict[str, Any]] = []
    triggers: list[dict[str, Any]] = []

    for pr in prs:
        if pr.get("isDraft"):
            continue
        number = int(pr["number"])
        title = str(pr.get("title") or "")
        base = str(pr.get("baseRefName") or "")
        state = str(pr.get("mergeStateStatus") or "UNKNOWN").upper()
        review = str(pr.get("reviewDecision") or "").upper()
        level = str(pr.get("level") or "").upper()
        sha = str(pr.get("headRefOid") or "")
        labels = _labels(pr)
        high = "severity:high" in labels
        full_ci = "full-ci" in labels
        e2e = full_ci or level in ("L2", "L3")
        line = _line(title)

        if base != "master":
            status, nxt = "目标不是主干", "不进队列"
            bucket = "skip"
        elif state == "DIRTY":
            status, nxt = "有冲突", "请作者线把主干合进来并解开"
            bucket = "dirty"
        elif state == "BEHIND":
            status, nxt = "落后主干", "请作者线把主干合进来，再等检查"
            bucket = "behind"
        elif _checks(pr) == "red" or state == "UNSTABLE":
            status, nxt = "检查失败", "移出队列，请作者线看失败的检查"
            bucket = "red"
        elif _checks(pr) != "green" or state != "CLEAN":
            status, nxt = "检查未完成", "本轮不催"
            bucket = "pending"
        elif review == "CHANGES_REQUESTED":
            status, nxt = "要改", "请作者线按审查意见改"
            bucket = "changes"
        elif e2e and review != "APPROVED":
            status, nxt = "等批准", f"{level or '高风险'} 批准后再跑组合验证"
            bucket = "wait"
        else:
            status = "可合并"
            nxt = "组合验证通过后请人合并"
            bucket = "ready"

        rows.append({
            "number": number,
            "high": high,
            "line": line,
            "status": status,
            "next": nxt,
            "url": str(pr.get("url") or ""),
        })

        if bucket == "dirty":
            comments.append(_comment(
                number, "dirty",
                "合并队列：这个 PR 和主干有冲突。请作者线把主干合进自己的分支并解开，"
                "不要 rebase，不要强推。队列不会改你的分支，也不会代为合并。",
            ))
        elif bucket == "behind":
            comments.append(_comment(
                number, "behind",
                "合并队列：这个 PR 落后主干。请作者线把主干合进自己的分支，等检查重新通过。"
                "队列不会改你的分支，也不会代为合并。",
            ))
        elif bucket == "red":
            comments.append(_comment(
                number, "red",
                "合并队列：检查没有通过，本轮移出队列。修复并重新变绿后再进入。"
                "队列不会代为合并。",
            ))
        elif bucket == "ready":
            triggers.append({
                "number": number,
                "with_e2e": e2e,
                "sha": sha,
                "marker": f"<!-- merge-queue:t2 {sha} -->",
                "body": (
                    f"合并队列：检查已通过。已触发组合验证"
                    f"（浏览器端到端：{'要跑' if e2e else '不跑'}）。"
                    "验证通过后请人合并，队列不会自己合并。\n"
                    f"<!-- merge-queue:t2 {sha} -->"
                ),
                "fallback_body": (
                    "合并队列：检查已通过，但这里没能自动触发组合验证。"
                    "请有权限的人运行：\n\n"
                    f"`gh workflow run t2-integration.yml -f pr={number} "
                    f"-f with_e2e={'true' if e2e else 'false'}`\n\n"
                    "通过后请人合并。\n"
                    f"<!-- merge-queue:t2-needed {sha} -->"
                ),
            })

    rows.sort(key=lambda row: (0 if row["high"] else 1, row["number"]))
    table = _table(rows)
    return {
        "rows": rows,
        "table": table,
        "issue_body": "<!-- merge-queue-snapshot -->\n\n" + table,
        "pr_comments": comments,
        "triggers": triggers,
    }


def _comment(number: int, kind: str, text: str) -> dict[str, str]:
    marker = f"<!-- merge-queue:{kind} -->"
    return {"number": number, "marker": marker, "body": f"{text}\n{marker}"}


def _table(rows: list[dict[str, Any]]) -> str:
    lines = [
        "合并队列只分类和提醒。不自动合并，不改别人的分支。",
        "",
        "| PR | 线 | 状态 | 下一步 |",
        "|---|---|---|---|",
    ]
    if not rows:
        lines.append("| — | — | 队列是空的 | — |")
    for row in rows:
        lines.append(
            f"| #{row['number']} | {row['line']} | {row['status']} | {row['next']} |"
        )
    return "\n".join(lines) + "\n"


def main(argv: list[str] | None = None) -> int:
    args = list(sys.argv[1:] if argv is None else argv)
    if len(args) != 1:
        print("用法：merge_queue.py <pr.json>", file=sys.stderr)
        return 2
    with open(args[0], encoding="utf-8") as handle:
        prs = json.load(handle)
    json.dump(plan(prs), sys.stdout, ensure_ascii=False, indent=2)
    sys.stdout.write("\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())

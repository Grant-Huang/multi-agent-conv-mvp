"""PR 分支名的线号与标题“[第N线]”是否一致（决定 2026-12-04-branch-per-issue，D-65·3）。

只警告、不阻断：任何情况下退出码都是 0。分支名或标题任一方没有线号时跳过
（例如 dependabot、审查会话由平台指定的 claude/ 分支）。

用法（CI 的 change-policy 作业里）：
    PR_HEAD_REF=<分支> PR_TITLE=<标题> python3 tools/ci/branch_line_check.py
"""

import os
import re
import sys

# line<N> 后必须跟 / 或 - 或结尾，避免把 line30 当成第 3 线
_BRANCH_LINE = re.compile(r"(?:^|/)line(\d+)(?:[/-]|$)")
_TITLE_LINE = re.compile(r"\[第(\d+)线\]")


def check(head_ref, title):
    """一致或无法判断时返回 None；不一致时返回一句警告。"""
    b = _BRANCH_LINE.search(head_ref or "")
    t = _TITLE_LINE.search(title or "")
    if not b or not t:
        return None
    if b.group(1) == t.group(1):
        return None
    return (
        f"分支 {head_ref} 属于第 {b.group(1)} 线，但 PR 标题写的是第 {t.group(1)} 线。"
        "请确认没有提交到别的线的分支（AGENTS.md「跨线分工」：一张单一个分支）。"
    )


def main():
    try:
        msg = check(os.environ.get("PR_HEAD_REF", ""), os.environ.get("PR_TITLE", ""))
        if msg:
            print(f"::warning title=分支与线号不一致::{msg}")
        else:
            print("分支与线号检查：一致或不适用")
    except Exception as exc:  # 只警告的检查不能影响门禁
        print(f"分支与线号检查出错（忽略）：{exc}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

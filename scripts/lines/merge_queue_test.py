#!/usr/bin/env python3
"""merge_queue.py 的分类测试。不联网。"""
from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import merge_queue as mq  # noqa: E402


def _pr(**kwargs):
    base = {
        "number": 1,
        "title": "[第1线] 示例",
        "isDraft": False,
        "baseRefName": "master",
        "mergeStateStatus": "CLEAN",
        "reviewDecision": "APPROVED",
        "statusCheckRollup": [{"status": "COMPLETED", "conclusion": "SUCCESS"}],
        "labels": [],
        "url": "https://example/1",
        "headRefOid": "abc",
        "level": "L1",
    }
    base.update(kwargs)
    return base


def test_draft_is_left_out():
    result = mq.plan([_pr(isDraft=True)])
    assert result["rows"] == []
    assert result["triggers"] == []


def test_dirty_asks_author_and_does_not_trigger():
    result = mq.plan([_pr(number=8, mergeStateStatus="DIRTY")])
    assert result["rows"][0]["status"] == "有冲突"
    assert result["triggers"] == []
    assert result["pr_comments"][0]["marker"] == "<!-- merge-queue:dirty -->"


def test_behind_asks_author_to_merge_master():
    result = mq.plan([_pr(number=9, mergeStateStatus="BEHIND")])
    assert result["rows"][0]["status"] == "落后主干"
    assert "不会改你的分支" in result["pr_comments"][0]["body"]
    assert result["triggers"] == []


def test_red_check_leaves_the_queue():
    result = mq.plan([_pr(
        statusCheckRollup=[{"status": "COMPLETED", "conclusion": "FAILURE"}],
    )])
    assert result["rows"][0]["status"] == "检查失败"
    assert result["triggers"] == []


def test_l1_ready_triggers_combination_without_browser():
    result = mq.plan([_pr(number=12, level="L1", headRefOid="sha12")])
    assert result["rows"][0]["status"] == "可合并"
    assert result["triggers"][0]["with_e2e"] is False
    assert "sha12" in result["triggers"][0]["marker"]


def test_l2_without_approval_waits():
    result = mq.plan([_pr(level="L2", reviewDecision="")])
    assert result["rows"][0]["status"] == "等批准"
    assert result["triggers"] == []


def test_l2_approved_triggers_browser():
    result = mq.plan([_pr(level="L2", reviewDecision="APPROVED")])
    assert result["triggers"][0]["with_e2e"] is True


def test_full_ci_label_runs_browser_even_on_l0():
    result = mq.plan([_pr(
        level="L0",
        reviewDecision="APPROVED",
        labels=[{"name": "full-ci"}],
    )])
    assert result["triggers"][0]["with_e2e"] is True


def test_high_severity_sorts_first():
    result = mq.plan([
        _pr(number=3, title="[第4线] 普通"),
        _pr(number=2, title="[第1线] 紧急", labels=[{"name": "severity:high"}]),
    ])
    assert [row["number"] for row in result["rows"]] == [2, 3]


def test_non_master_base_is_not_queued():
    result = mq.plan([_pr(baseRefName="some-feature")])
    assert result["rows"][0]["status"] == "目标不是主干"
    assert result["triggers"] == []


def test_cli_prints_json():
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "prs.json"
        path.write_text(json.dumps([_pr(number=4)]), encoding="utf-8")
        proc = subprocess.run(
            [sys.executable, str(HERE / "merge_queue.py"), str(path)],
            check=True, capture_output=True, text=True,
        )
    data = json.loads(proc.stdout)
    assert data["rows"][0]["number"] == 4


def main() -> int:
    tests = [value for name, value in globals().items() if name.startswith("test_")]
    failed = 0
    for test in tests:
        try:
            test()
            print(f"ok   {test.__name__}")
        except Exception as exc:  # noqa: BLE001
            failed += 1
            print(f"FAIL {test.__name__}: {exc}")
    print(f"失败 {failed} 项")
    return 1 if failed else 0


if __name__ == "__main__":
    result = main()
    if result:
        raise RuntimeError("分类测试没有通过")

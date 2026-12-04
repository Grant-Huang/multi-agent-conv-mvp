"""branch_line_check.py 的测试（决定 2026-12-04-branch-per-issue，D-65·3）。

分支名里的线号与 PR 标题“[第N线]”不一致时只警告；任一方没有线号时跳过。
"""

import branch_line_check as blc


def test_consistent_line_no_warning():
    assert blc.check("line3/684-mock-mes", "[第3线][L1] 接入 Mock MES") is None


def test_platform_prefix_consistent():
    assert blc.check("cursor/line4-issue590-m2", "[第4线][L2] M2 署名") is None


def test_mismatch_warns():
    msg = blc.check("cursor/line4-issue590-m2", "[第3线][L2] 某改动")
    assert msg is not None
    assert "第 4 线" in msg and "第 3 线" in msg


def test_line30_is_not_line3():
    msg = blc.check("line30/1-x", "[第3线][L0] x")
    assert msg is not None


def test_branch_without_line_skipped():
    assert blc.check("claude/nice-goodall-ipylh7", "[审查][L0] x") is None
    assert blc.check("dependabot/npm/foo-1.2", "Bump foo") is None


def test_title_without_line_skipped():
    assert blc.check("line3/684-x", "fix: something") is None


def test_main_never_fails(monkeypatch, capsys):
    monkeypatch.setenv("PR_HEAD_REF", "line4/1-x")
    monkeypatch.setenv("PR_TITLE", "[第3线][L0] x")
    assert blc.main() == 0
    assert "::warning" in capsys.readouterr().out

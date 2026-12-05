"""audit_gate.py 的测试（#723：只豁免 GHSA-mrhx-c7xc-m3w5，其余高危仍然失败）。

样本 `fixtures/npm_audit_zod.json` 是对 #722 分支依赖清单实际运行
`npm audit --omit=dev --json` 的输出：4 个高危包，都来自 zod 的同一条公告。
"""

import json
from datetime import date
from pathlib import Path

import audit_gate as ag

FIXTURE = Path(__file__).parent / "fixtures" / "npm_audit_zod.json"
ZOD_ID = "GHSA-mrhx-c7xc-m3w5"
TODAY = date(2026, 12, 5)


def real_audit():
    return json.loads(FIXTURE.read_text(encoding="utf-8"))


def zod_exemption(until="2026-12-31"):
    return {
        "id": ZOD_ID,
        "until": until,
        "reason": "@a2ui/react 0.17.0 要求 zod 3.x，升 zod 4 会让图表卡渲染失败",
        "remove_when": "@a2ui/react 支持 zod 4 且 web/e2e/view-card.spec.ts 在 zod 4 下通过",
    }


def advisory(ghsa, severity="high", name="fake-pkg"):
    return {
        "source": 1,
        "name": name,
        "title": "fake",
        "url": f"https://github.com/advisories/{ghsa}",
        "severity": severity,
        "range": "<9.9.9",
    }


def audit_with(vulns):
    return {"auditReportVersion": 2, "vulnerabilities": vulns, "metadata": {}}


def vuln(name, severity, via):
    return {"name": name, "severity": severity, "via": via}


def test_real_zod_audit_is_clean_when_exempted():
    result = ag.evaluate(real_audit(), [zod_exemption()], TODAY)
    assert result.blocking == []
    assert result.exempted == [ZOD_ID]


def test_real_zod_audit_fails_without_exemption():
    result = ag.evaluate(real_audit(), [], TODAY)
    assert ZOD_ID in result.blocking[0]


def test_exemption_expires_after_until_date():
    result = ag.evaluate(real_audit(), [zod_exemption("2026-12-31")], date(2027, 1, 1))
    assert result.blocking != []
    assert result.exempted == []


def test_exemption_is_valid_on_until_date():
    result = ag.evaluate(real_audit(), [zod_exemption("2026-12-31")], date(2026, 12, 31))
    assert result.blocking == []


def test_other_high_advisory_still_fails():
    audit = real_audit()
    audit["vulnerabilities"]["fake-pkg"] = vuln(
        "fake-pkg", "high", [advisory("GHSA-aaaa-bbbb-cccc")]
    )
    result = ag.evaluate(audit, [zod_exemption()], TODAY)
    assert len(result.blocking) == 1
    assert "GHSA-aaaa-bbbb-cccc" in result.blocking[0]
    assert ZOD_ID not in result.blocking[0]


def test_critical_advisory_is_not_exempted_by_a_high_exemption():
    audit = audit_with({"x": vuln("x", "critical", [advisory("GHSA-crit-0000-0001", "critical")])})
    result = ag.evaluate(audit, [zod_exemption()], TODAY)
    assert "GHSA-crit-0000-0001" in result.blocking[0]


def test_moderate_and_low_do_not_block():
    audit = audit_with(
        {
            "a": vuln("a", "moderate", [advisory("GHSA-mmmm-0000-0001", "moderate")]),
            "b": vuln("b", "low", [advisory("GHSA-llll-0000-0001", "low")]),
        }
    )
    result = ag.evaluate(audit, [], TODAY)
    assert result.blocking == []


def test_clean_audit_passes():
    result = ag.evaluate(audit_with({}), [], TODAY)
    assert result.blocking == []


def test_high_package_without_resolvable_advisory_fails_closed():
    audit = audit_with({"orphan": vuln("orphan", "high", ["not-in-report"])})
    result = ag.evaluate(audit, [zod_exemption()], TODAY)
    assert result.blocking != []
    assert "orphan" in result.blocking[0]


def test_cyclic_via_does_not_hang():
    audit = audit_with(
        {
            "a": vuln("a", "high", ["b"]),
            "b": vuln("b", "high", ["a"]),
        }
    )
    result = ag.evaluate(audit, [], TODAY)
    assert result.blocking != []


def test_exemption_for_other_id_does_not_cover_zod():
    other = dict(zod_exemption(), id="GHSA-zzzz-zzzz-zzzz")
    result = ag.evaluate(real_audit(), [other], TODAY)
    assert ZOD_ID in result.blocking[0]


def test_load_exemptions_requires_reason_until_and_remove_when(tmp_path):
    for missing in ("reason", "until", "remove_when"):
        item = zod_exemption()
        del item[missing]
        path = tmp_path / f"no_{missing}.json"
        path.write_text(json.dumps({"exemptions": [item]}), encoding="utf-8")
        try:
            ag.load_exemptions(path)
        except ValueError as exc:
            assert missing in str(exc)
        else:
            raise AssertionError(f"缺少 {missing} 应当被拒绝")


def test_load_exemptions_rejects_bad_date(tmp_path):
    path = tmp_path / "bad.json"
    path.write_text(json.dumps({"exemptions": [zod_exemption("2026/12/31")]}), encoding="utf-8")
    try:
        ag.load_exemptions(path)
    except ValueError as exc:
        assert "until" in str(exc)
    else:
        raise AssertionError("日期格式错误应当被拒绝")


def test_repo_exemption_file_is_valid_and_only_covers_zod():
    repo_file = Path(__file__).parent.parent / "audit-exemptions.json"
    exemptions = ag.load_exemptions(repo_file)
    assert [e["id"] for e in exemptions] == [ZOD_ID]
    assert exemptions[0]["until"] <= "2026-12-31"


def test_main_exit_codes(tmp_path, capsys):
    audit_path = tmp_path / "audit.json"
    ex_path = tmp_path / "ex.json"
    audit_path.write_text(FIXTURE.read_text(encoding="utf-8"), encoding="utf-8")
    ex_path.write_text(json.dumps({"exemptions": [zod_exemption()]}), encoding="utf-8")
    ok = ag.main(["--audit-json", str(audit_path), "--exemptions", str(ex_path),
                  "--today", "2026-12-05"])
    assert ok == 0
    assert ZOD_ID in capsys.readouterr().out

    ex_path.write_text(json.dumps({"exemptions": []}), encoding="utf-8")
    bad = ag.main(["--audit-json", str(audit_path), "--exemptions", str(ex_path),
                   "--today", "2026-12-05"])
    assert bad == 1


def test_main_fails_closed_on_broken_input(tmp_path):
    ex_path = tmp_path / "ex.json"
    ex_path.write_text(json.dumps({"exemptions": [zod_exemption()]}), encoding="utf-8")
    cases = {
        "empty.json": "",
        "garbage.json": "not json",
        "npm_error.json": json.dumps({"error": {"code": "ENOTFOUND", "summary": "offline"}}),
        "no_vulns.json": json.dumps({"auditReportVersion": 2}),
    }
    for name, content in cases.items():
        path = tmp_path / name
        path.write_text(content, encoding="utf-8")
        code = ag.main(["--audit-json", str(path), "--exemptions", str(ex_path),
                        "--today", "2026-12-05"])
        assert code == 1, name


def test_main_missing_audit_file_fails_closed(tmp_path):
    ex_path = tmp_path / "ex.json"
    ex_path.write_text(json.dumps({"exemptions": []}), encoding="utf-8")
    code = ag.main(["--audit-json", str(tmp_path / "nope.json"), "--exemptions", str(ex_path)])
    assert code == 1

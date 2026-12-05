"""npm audit 门禁：按公告编号做限期豁免，其余高危照旧失败（#723）。

CI 里原来是 `npm audit --omit=dev --audit-level=high`。它无法只放过某一条公告，
于是改为：先 `npm audit --omit=dev --json > audit.json`，再由本脚本判定。

规则：
- 严重度为 high / critical 的公告才阻断（与 `--audit-level=high` 一致）；
- 只有 `audit-exemptions.json` 里列出、且今天不晚于 `until` 的公告编号（GHSA）才放过；
  过期即失效，门禁重新变红，强制有人复查；
- 豁免按公告编号，不按包名，也不按严重度整体放宽；
- 输入异常（文件缺失、空文件、不是 JSON、npm 报错、没有 vulnerabilities 字段）一律失败，
  避免审计本身挂了却被当成通过；
- 某个高危包顺着 via 找不到任何公告时按失败处理（无法判断是否被豁免）。

用法：
    python3 tools/ci/audit_gate.py --audit-json web/audit.json \
        --exemptions tools/ci/audit-exemptions.json

只使用 Python 标准库。
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from dataclasses import dataclass, field
from datetime import date
from pathlib import Path

BLOCKING_SEVERITIES = {"high", "critical"}
_GHSA = re.compile(r"GHSA-[0-9a-z]{4}-[0-9a-z]{4}-[0-9a-z]{4}", re.IGNORECASE)
_REQUIRED_FIELDS = ("id", "until", "reason", "remove_when")


@dataclass
class Result:
    """blocking：仍然阻断的条目（给人看的一行行说明）；exempted：本次被放过的公告编号。"""

    blocking: list[str] = field(default_factory=list)
    exempted: list[str] = field(default_factory=list)


def advisory_id(entry: dict) -> str:
    """从 via 里的公告对象取 GHSA 编号；取不到时退回 url 或 source。"""
    url = str(entry.get("url", ""))
    match = _GHSA.search(url)
    if match:
        return match.group(0)
    return url or str(entry.get("source", "unknown"))


def _advisories_of(name: str, vulns: dict, seen: set) -> list[dict]:
    """顺着 via 找到某个包背后的全部公告对象；环用 seen 截断。"""
    if name in seen or name not in vulns:
        return []
    seen.add(name)
    found: list[dict] = []
    for via in vulns[name].get("via", []):
        if isinstance(via, dict):
            found.append(via)
        elif isinstance(via, str):
            found.extend(_advisories_of(via, vulns, seen))
    return found


def _normalize_id(value: str) -> str:
    match = _GHSA.search(value)
    if not match:
        return value
    parts = match.group(0).split("-")
    return "-".join(["GHSA"] + [p.lower() for p in parts[1:]])


def evaluate(audit: dict, exemptions: list[dict], today: date) -> Result:
    """对 `npm audit --json` 的解析结果做判定。"""
    vulns = audit.get("vulnerabilities", {})
    active = {
        _normalize_id(e["id"]): e
        for e in exemptions
        if date.fromisoformat(e["until"]) >= today
    }
    result = Result()
    blocked: dict[str, str] = {}
    exempted: set[str] = set()
    orphans: list[str] = []

    for name, info in vulns.items():
        if info.get("severity") not in BLOCKING_SEVERITIES:
            continue
        advisories = _advisories_of(name, vulns, set())
        advisories = [a for a in advisories if a.get("severity") in BLOCKING_SEVERITIES]
        if not advisories:
            orphans.append(name)
            continue
        for adv in advisories:
            ghsa = _normalize_id(advisory_id(adv))
            if ghsa in active and adv.get("severity") == "high":
                exempted.add(ghsa)
            else:
                blocked[ghsa] = (
                    f"{ghsa}（{adv.get('severity')}）{adv.get('name', name)}："
                    f"{adv.get('title', '')}"
                )

    result.blocking = [blocked[k] for k in sorted(blocked)]
    result.blocking += [
        f"{name}：高危但找不到对应公告，无法判断是否已豁免（按失败处理）"
        for name in sorted(set(orphans))
    ]
    result.exempted = sorted(exempted)
    return result


def load_exemptions(path: Path) -> list[dict]:
    """读取并校验豁免清单；缺字段、日期不是 YYYY-MM-DD 时抛 ValueError。"""
    data = json.loads(Path(path).read_text(encoding="utf-8"))
    items = data.get("exemptions", [])
    for item in items:
        for key in _REQUIRED_FIELDS:
            if not str(item.get(key, "")).strip():
                raise ValueError(f"豁免项缺少 {key}：{item}")
        try:
            date.fromisoformat(item["until"])
        except ValueError as exc:
            raise ValueError(f"豁免项 until 必须是 YYYY-MM-DD：{item['until']}") from exc
        if not _GHSA.fullmatch(item["id"]):
            raise ValueError(f"豁免项 id 必须是 GHSA 编号：{item['id']}")
    return items


def load_audit(path: Path) -> dict:
    """读取 npm audit 的 JSON；任何异常都抛 ValueError，让调用方按失败处理。"""
    try:
        text = Path(path).read_text(encoding="utf-8")
    except OSError as exc:
        raise ValueError(f"读不到审计结果 {path}：{exc}") from exc
    if not text.strip():
        raise ValueError("审计结果为空（npm audit 可能没有跑成功）")
    try:
        data = json.loads(text)
    except json.JSONDecodeError as exc:
        raise ValueError(f"审计结果不是 JSON：{exc}") from exc
    if not isinstance(data, dict):
        raise ValueError("审计结果格式不对")
    if "error" in data:
        raise ValueError(f"npm audit 报错：{json.dumps(data['error'], ensure_ascii=False)}")
    if "vulnerabilities" not in data:
        raise ValueError("审计结果里没有 vulnerabilities 字段")
    return data


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="npm audit 门禁（按公告编号限期豁免）")
    parser.add_argument("--audit-json", required=True, help="npm audit --json 的输出文件")
    parser.add_argument("--exemptions", default="tools/ci/audit-exemptions.json")
    parser.add_argument("--today", help="仅测试用：YYYY-MM-DD，默认今天（UTC 日期以运行机为准）")
    args = parser.parse_args(argv)

    try:
        today = date.fromisoformat(args.today) if args.today else date.today()
        exemptions = load_exemptions(Path(args.exemptions))
        audit = load_audit(Path(args.audit_json))
    except (ValueError, OSError) as exc:
        print(f"::error title=npm audit 门禁::{exc}")
        return 1

    result = evaluate(audit, exemptions, today)
    for ghsa in result.exempted:
        item = next(e for e in exemptions if _normalize_id(e["id"]) == ghsa)
        print(
            f"::warning title=npm audit 豁免::{ghsa} 豁免到 {item['until']}；"
            f"撤销条件：{item['remove_when']}"
        )
    if result.blocking:
        for line in result.blocking:
            print(f"::error title=npm audit 高危公告::{line}")
        return 1
    print("npm audit 门禁：通过（除已登记且未过期的豁免外，无高危公告）")
    return 0


if __name__ == "__main__":
    sys.exit(main())

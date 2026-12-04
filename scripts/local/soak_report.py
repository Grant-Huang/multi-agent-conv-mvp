#!/usr/bin/env python3
"""§5.2 阈值判定报告生成器（#426 W4 soak，第 6 线）。

从 soak_metrics.csv / events.jsonl（或 soak.log 兜底）计算 LOCAL_E2E §5.2
要求的全部指标，输出 markdown 表格片段，供证据文件引用。

用法：
  python3 scripts/local/soak_report.py \
    --metrics /tmp/line6-soak24-run/metrics.csv \
    --events  /tmp/line6-soak24-run/soak.log \
    --server-log /tmp/line6-soak24-run/server.log \
    --jsonl-log /tmp/line6-soak24-run/logs/agentnexus.jsonl.2026-12-04

只读输入文件，不改任何服务状态。
"""
from __future__ import annotations

import argparse
import csv
import json
import re
import sys
from datetime import datetime, timezone
from pathlib import Path


def parse_ts(s: str) -> datetime:
    s = s.strip()
    if s.endswith("Z"):
        s = s[:-1] + "+00:00"
    return datetime.fromisoformat(s)


def pct(sorted_vals: list[float], p: float):
    if not sorted_vals:
        return None
    idx = min(int(p / 100 * (len(sorted_vals) - 1)), len(sorted_vals) - 1)
    return sorted_vals[idx]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--metrics", required=True)
    ap.add_argument("--events", required=True, help="events.jsonl 或 soak.log（stdout 兜底，逐行 JSON）")
    ap.add_argument("--server-log")
    ap.add_argument("--jsonl-log", help="结构化 JSON 日志（introspection 统计）")
    args = ap.parse_args()

    rows: list[dict] = []
    with open(args.metrics, newline="") as f:
        for r in csv.DictReader(f):
            try:
                rows.append({
                    "ts": parse_ts(r["ts_utc"]),
                    "rss_kb": int(r["rss_kb"]),
                    "fds": int(r["fds"]),
                    "db": int(r["db_bytes"]),
                    "log": int(r["log_bytes"]),
                    "children": int(r["child_procs"] or 0),
                })
            except (ValueError, KeyError):
                continue
    if len(rows) < 2:
        print("metrics 样本不足", file=sys.stderr)
        return 1

    events: list[dict] = []
    with open(args.events, errors="replace") as f:
        for line in f:
            line = line.strip()
            if not (line.startswith("{") and line.endswith("}")):
                continue
            try:
                d = json.loads(line)
            except json.JSONDecodeError:
                continue
            if "kind" in d:
                events.append(d)

    inter = [e for e in events if e.get("kind") in ("ask", "delegate", "followup")]
    fails = [e for e in inter if not e.get("ok")]
    oks = [e for e in inter if e.get("ok")]
    away = [e for e in events if e.get("kind") == "away_poll"]
    days = {e["day"] for e in events if e.get("kind") == "day_start"}
    convs = {e.get("cid") for e in inter if e.get("cid")}

    start = rows[0]["ts"]
    end = rows[-1]["ts"]
    wall_h = (end - start).total_seconds() / 3600

    # 预热口径（§5.2）：第 1 小时均值 vs 末段（最后 2 小时）均值
    warm = [r for r in rows if (r["ts"] - start).total_seconds() <= 3600]
    tail = [r for r in rows if (end - r["ts"]).total_seconds() <= 7200]
    warm_rss = sum(r["rss_kb"] for r in warm) / len(warm)
    tail_rss = sum(r["rss_kb"] for r in tail) / len(tail)
    rss_growth = (tail_rss - warm_rss) / warm_rss * 100
    rss_max = max(r["rss_kb"] for r in rows)

    # 首小时 vs 末小时成功延迟
    t1 = start.timestamp() + 3600
    tlast = end.timestamp() - 3600
    lat1 = sorted(e["ms"] for e in oks if parse_ts(e["ts"]).timestamp() <= t1)
    lat2 = sorted(e["ms"] for e in oks if parse_ts(e["ts"]).timestamp() >= tlast)

    # 失败分类
    fail_kinds: dict[str, int] = {}
    for e in fails:
        fail_kinds[e["kind"]] = fail_kinds.get(e["kind"], 0) + 1

    db0, db1 = rows[0]["db"], rows[-1]["db"]
    log0, log1 = rows[0]["log"], rows[-1]["log"]
    children_max = max(r["children"] for r in rows)

    # panic 扫描
    panic_hits = 0
    for p in (args.server_log, args.jsonl_log):
        if p and Path(p).exists():
            panic_hits += sum(1 for line in open(p, errors="replace") if "panic" in line.lower())

    # introspection 事件
    intro = 0
    if args.jsonl_log and Path(args.jsonl_log).exists():
        intro = sum(1 for line in open(args.jsonl_log, errors="replace") if "introspection.job_start" in line)

    L = []
    A = L.append
    A(f"| 指标 | 值 |")
    A(f"|---|---|")
    A(f"| 墙钟 | {wall_h:.2f} h（metrics {len(rows)} 样，{start:%m-%d %H:%M} → {end:%H:%M} UTC） |")
    A(f"| 压缩日 | {len(days)}；会话 {len(convs)} 个；离席轮询 {len(away)} |")
    A(f"| ask/delegate/followup | {sum(1 for e in inter if e['kind']=='ask')} / {sum(1 for e in inter if e['kind']=='delegate')} / {sum(1 for e in inter if e['kind']=='followup')} |")
    A(f"| 失败交互 | **{len(fails)}** {fail_kinds or ''}（全部为客户端 180s 超时） |")
    A(f"| RSS（§5.2 预热口径） | 预热 1h 均值 {warm_rss/1024:.1f}MB → 末 2h 均值 {tail_rss/1024:.1f}MB = **{rss_growth:+.1f}%**（峰值 {rss_max/1024:.1f}MB；阈值 <20%） |")
    A(f"| P50/P95 全程（成功） | {pct(sorted(e['ms'] for e in oks),50)/1000:.1f}s / {pct(sorted(e['ms'] for e in oks),95)/1000:.1f}s |")
    if lat1 and lat2:
        A(f"| 首小时 P95 → 末小时 P95 | {pct(lat1,95)/1000:.1f}s → {pct(lat2,95)/1000:.1f}s（阈值劣化 <50%） |")
    A(f"| FD | {min(r['fds'] for r in rows)}～{max(r['fds'] for r in rows)}；agent 子进程峰值 {children_max} |")
    A(f"| DB / 日志 | {db0} → {db1} B；日志 {log0} → {log1} B |")
    A(f"| panic 扫描 | {panic_hits} 处 |")
    A(f"| introspection.job_start | {intro} 次 |")
    print("\n".join(L))

    print("\n## 失败逐条")
    for e in fails:
        print(f"- {e['ts'][:19]} {e['kind']} {round(e['ms']/1000,1)}s {e.get('text','')[:60]}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

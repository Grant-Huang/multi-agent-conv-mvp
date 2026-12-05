#!/usr/bin/env python3
"""S2 轨迹对比（#685）：对归一化轨迹导出做协议断言。

输入是两边导出的归一化轨迹 JSON（本仓侧由 `cargo test -p an-des --test s2_dump`
在 S2_DUMP=1 时写到 docs/testing/evidence/s2-an-des-*.json；MOM-MCP 侧由
run_mom_des.py 产出同一 schema——engine 字段不同）。schema 见 tools/s2/README.md。

子命令（对应 #685 对比协议的三类断言）：
  replay   A B                     断言 ③：同引擎同输入两次导出逐字段一致。
  intervention base interp --until M
                                   断言 ①②：干预点 M 之前事件前缀逐事件不变，
                                   之后事件序列必须改变。
  cross A B --map map.yaml         跨内核语义对比：把两边事件类按映射表归一到
                                   统一业务词表后，比对归一化事件类序列的相对
                                   顺序（分钟不要求相等，内核不同源）。

差异输出为 JSON（stdout），供报告引用；断言失败以非零码退出。
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

# 事件序列元素的键（分钟 + 业务显著字段；跨内核对比只取 kind/asset/batch/customer）。
SEQ_KEYS = ("kind", "asset", "batch", "customer")


def load(path: str) -> dict:
    data = json.loads(Path(path).read_text(encoding="utf-8"))
    if "events" not in data or "engine" not in data:
        sys.exit(f"{path}: 不是归一化轨迹导出（缺 engine/events）")
    return data


def seq(event: dict, keys=SEQ_KEYS) -> tuple:
    return tuple(event.get(k) for k in keys)


def cmd_replay(a_path: str, b_path: str) -> int:
    a, b = load(a_path), load(b_path)
    for key in ("engine", "seed", "start_minute", "horizon_minutes"):
        if a[key] != b[key]:
            sys.exit(f"replay: {key} 不一致（{a[key]} vs {b[key]}）——不是同输入，断言 ③ 不适用")
    if a["events"] != b["events"]:
        diffs = [
            {"index": i, "a": x, "b": y}
            for i, (x, y) in enumerate(zip(a["events"], b["events"]))
            if x != y
        ]
        print(json.dumps({"assertion": "replay", "pass": False, "diffs": diffs[:20],
                          "note": f"共 {len(a['events'])} vs {len(b['events'])} 个事件"}, ensure_ascii=False, indent=2))
        return 1
    print(json.dumps({"assertion": "replay", "pass": True,
                      "engines": [a["engine"], b["engine"]], "events": len(a["events"])}, ensure_ascii=False))
    return 0


def cmd_intervention(base_path: str, interp_path: str, until: int) -> int:
    base, interp = load(base_path), load(interp_path)
    if base["engine"] != interp["engine"] or base["seed"] != interp["seed"]:
        sys.exit("intervention: 两份导出必须同引擎同种子（比较干预前后的同源轨迹）")
    pre_b = [e for e in base["events"] if e["minute"] < until]
    pre_i = [e for e in interp["events"] if e["minute"] < until]
    post_changed = [
        seq(e) for e in base["events"][len(pre_b):] if seq(e) not in
        [seq(x) for x in interp["events"][len(pre_i):]]
    ]
    result = {
        "assertion": "intervention",
        "engine": base["engine"],
        "until_minute": until,
        "prefix_frozen": pre_b == pre_i,
        "prefix_events": len(pre_b),
        "future_changed": len(post_changed) > 0 or base["events"][len(pre_b):] != interp["events"][len(pre_i):],
        "future_only_in_base": [seq(e) for e in base["events"][len(pre_b):]][:20],
    }
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return 0 if (result["prefix_frozen"] and result["future_changed"]) else 1


def cmd_cross(a_path: str, b_path: str, map_path: str) -> int:
    table = json.loads(Path(map_path).read_text(encoding="utf-8"))
    # 表结构：{"<engine>": {"<原始kind>": "<统一业务类>"}}；未映射 kind 记为 unmapped。
    def normalized(data: dict) -> list[tuple]:
        mapping = table.get(data["engine"], {})
        out = []
        for e in data["events"]:
            out.append((e["minute"], mapping.get(e["kind"], "unmapped"),) + seq(e)[1:])
        return out

    a_seq, b_seq = normalized(load(a_path)), normalized(load(b_path))
    a_classes = [x[1] for x in a_seq if x[1] != "unmapped"]
    b_classes = [x[1] for x in b_seq if x[1] != "unmapped"]
    common = [c for c in a_classes if c in b_classes]
    order_ok = [c for c in common] == [c for c in sorted(common, key=a_classes.index)] and all(
        b_classes.index(common[i]) < b_classes.index(common[i + 1]) for i in range(len(common) - 1)
    )
    result = {
        "assertion": "cross_semantic",
        "engines": [load(a_path)["engine"], load(b_path)["engine"]],
        "common_classes": common,
        "relative_order_consistent": order_ok,
        "unmapped_kinds": sorted(
            {e["kind"] for e in load(a_path)["events"] if e["kind"] not in table.get(load(a_path)["engine"], {})}
            | {e["kind"] for e in load(b_path)["events"] if e["kind"] not in table.get(load(b_path)["engine"], {})}
        ),
    }
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return 0 if order_ok and common else 1


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("replay"); p.add_argument("a"); p.add_argument("b")
    p = sub.add_parser("intervention")
    p.add_argument("base"); p.add_argument("interp"); p.add_argument("--until", type=int, required=True)
    p = sub.add_parser("cross"); p.add_argument("a"); p.add_argument("b"); p.add_argument("--map", required=True)
    args = parser.parse_args()
    if args.cmd == "replay":
        sys.exit(cmd_replay(args.a, args.b))
    if args.cmd == "intervention":
        sys.exit(cmd_intervention(args.base, args.interp, args.until))
    sys.exit(cmd_cross(args.a, args.b, args.map))


if __name__ == "__main__":
    main()

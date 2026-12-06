#!/usr/bin/env python3
"""S2 轨迹对比（#685）：an-des 侧干预轨迹导出（协议断言 ①②③ 的本仓半边）。

驱动 `an-des-mcp`（stdio，一进程一仿真）：
simulation_create(script, seed, start 497, horizon 240) → 推进到干预点（质量事件之后）
→ maintenance_order_create（CNC-XX 停机维修）→ 推进到场景终点 → events_poll 导出。

输出归一化 JSON（与 dump_trajectory.rs 同形状）到 stdout；含干预前前缀与干预后全轨迹，
供与前缀断言（①已发生不变 ②未来随干预改变）对比。

用法：andes_intervention.py <andes_mcp_bin> [intervene_minute] [seed] [pattern] [horizon_minutes]
（默认 seed=1 script horizon=240；动态对比示例：7 unconstrained 240）
"""
import json
import subprocess
import sys


def rpc(proc, mid, method, params):
    proc.stdin.write(json.dumps({"jsonrpc": "2.0", "id": mid, "method": method, "params": params}) + "\n")
    proc.stdin.flush()
    while True:
        r = json.loads(proc.stdout.readline())
        if r.get("id") == mid:
            return r


def drain(proc, mid_box, sim_id, after):
    """读完事件页直到空页，返回 (事件列表, 新 after)。"""
    events = []
    while True:
        mid_box[0] += 1
        r = rpc(proc, mid_box[0], "tools/call", {"name": "events_poll",
                                                 "arguments": {"simulation_id": sim_id, "cursor": after, "limit": 100}})
        page = r["result"]["structuredContent"]
        batch = page.get("events", [])
        events.extend(batch)
        nxt = page.get("next_cursor")
        if not batch or nxt is None or nxt <= after:
            return events, (nxt if nxt is not None else after)
        after = nxt


def main():
    if len(sys.argv) < 2:
        print(__doc__, file=sys.stderr)
        sys.exit(2)
    bin_path = sys.argv[1]
    iv_minute = int(sys.argv[2]) if len(sys.argv) > 2 else 512
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    pattern = sys.argv[4] if len(sys.argv) > 4 else "script"
    horizon = int(sys.argv[5]) if len(sys.argv) > 5 else 240
    proc = subprocess.Popen([bin_path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
    mid_box = [0]
    try:
        mid_box[0] += 1
        rpc(proc, mid_box[0], "initialize", {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "s2-trajectory", "version": "0.1"}})
        proc.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
        proc.stdin.flush()

        mid_box[0] += 1
        r = rpc(proc, mid_box[0], "tools/call", {"name": "simulation_create", "arguments": {
            "name": "s2-p0",
            "factory": None,
            "scenario": {"seed": seed, "pattern": {"kind": pattern},
                         "start_minute": 497, "horizon_minutes": horizon, "mechanisms": None}}})
        sim = r["result"]["structuredContent"]
        sim_id = sim["simulation_id"]

        def advance(to_minute):
            mid_box[0] += 1
            r = rpc(proc, mid_box[0], "tools/call", {"name": "simulation_advance",
                                                     "arguments": {"simulation_id": sim_id, "to_minute": to_minute}})
            out = r["result"]["structuredContent"]
            if not out.get("ok", True):
                sys.exit("advance(weitere) 失败: " + json.dumps(out, ensure_ascii=False))
            return out

        advance(iv_minute)
        prefix, _ = drain(proc, mid_box, sim_id, 0)

        mid_box[0] += 1
        r = rpc(proc, mid_box[0], "tools/call", {"name": "maintenance_order_create", "arguments": {
            "simulation_id": sim_id, "machine": "CNC-XX", "start_minute": iv_minute,
            "idempotency_key": "s2-harness-maint-1", "approval_ref": "s2-harness-approval-1"}})
        receipt = r["result"]["structuredContent"]
        if not receipt.get("ok", True):
            sys.exit("maintenance_order_create 失败: " + json.dumps(receipt, ensure_ascii=False))

        advance(497 + 240)
        events, _ = drain(proc, mid_box, sim_id, 0)

        def norm(es):
            return [{"minute": e.get("occurred_at", e.get("minute")),
                     "kind": e.get("kind", e.get("event")),
                     "asset": e.get("asset"), "payload": e.get("payload", e)} for e in es]

        json.dump({
            "engine": "an-des",
            "mode": "intervened",
            "seed": seed, "pattern": pattern, "start_minute": 497, "horizon_minutes": horizon,
            "intervention": {"kind": "maintenance", "machine": "CNC-XX",
                             "start_minute": iv_minute, "receipt": receipt},
            "prefix_events": norm(prefix),
            "events": norm(events),
        }, sys.stdout, ensure_ascii=False, indent=2)
        sys.stdout.write("\n")
    finally:
        proc.kill()


if __name__ == "__main__":
    main()

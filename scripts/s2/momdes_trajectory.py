#!/usr/bin/env python3
"""S2 轨迹对比（#685）：MOM-MCP mom-des 侧归一化轨迹导出。

驱动 `mom-mcp stdio --db <tmp> --world-execute`（受信端，可创建运行并推进）：
open_scenario(cnc v2；受信端 schema 不收 seed，固定默认 1，与 P0 对比口径一致) → advance_to 逐分钟推进 → read_events 续读到空页，
按与 crates/des/examples/dump_trajectory.rs 相同的归一化形状输出 JSON 到 stdout。

用法：momdes_trajectory.py <mom_mcp_bin> <seed> <minutes> [hold_minute hold_work_order hold_reason]
  （可选干预：在 hold_minute 对 hold_work_order 下停工决策，顶层带 authorization_ref）
协议见 #685；事件归一化字段 (minute, kind, payload 显著字段)。
"""
import json, subprocess, sys, tempfile, os, shutil

MAX_LINE = 1 << 22

def rpc(proc, mid, method, params):
    line = json.dumps({"jsonrpc": "2.0", "id": mid, "method": method, "params": params})
    proc.stdin.write(line + "\n")
    proc.stdin.flush()
    while True:
        resp = json.loads(proc.stdout.readline())
        if resp.get("id") == mid:
            return resp
        # 忽略通知（notifications/*）

def main():
    if len(sys.argv) not in (4, 7):
        print(__doc__, file=sys.stderr)
        sys.exit(2)
    bin_path, seed, minutes = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
    hold = None
    if len(sys.argv) >= 7:
        hold = {"minute": int(sys.argv[4]), "work_order": sys.argv[5], "reason": sys.argv[6]}
    db = tempfile.mkdtemp(prefix="s2-momdes-")
    proc = subprocess.Popen(
        [bin_path, "stdio", "--db", os.path.join(db, "runs.sqlite"), "--world-execute"],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1,
    )
    mid = 0
    try:
        mid += 1
        r = rpc(proc, mid, "initialize", {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "s2-trajectory", "version": "0.1"},
        })
        if "result" not in r:
            sys.exit(f"握手失败: {r}")
        proc.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
        proc.stdin.flush()

        mid += 1
        r = rpc(proc, mid, "tools/call", {"name": "open_scenario",
            "arguments": {"scenario_id": "cnc", "version": 2}})
        opened = r["result"]["structuredContent"]
        run_id = opened["run_id"]
        fingerprint = opened.get("scenario_fingerprint")

        events, seen = [], set()
        business_cursor = 0
        hold_done = False
        hold_receipt = None
        for t in range(1, minutes + 1):
            mid += 1
            r = rpc(proc, mid, "tools/call", {"name": "advance_to",
                "arguments": {"run_id": run_id, "target_minute": t}})
            step = r["result"]["structuredContent"]
            if not step.get("ok"):
                sys.exit(f"advance_to({t}) 失败: {step}")
            business_cursor = step.get("business_cursor", business_cursor)
            if hold and not hold_done and t == hold["minute"]:
                # readiness → release 两步链（v2 快照口径）
                mid += 1
                r = rpc(proc, mid, "tools/call", {"name": "call_tool", "arguments": {
                    "run_id": run_id, "name": "get_release_readiness",
                    "arguments": {"work_order": hold["work_order"]}}})
                ready = r["result"]["structuredContent"]
                args = {"work_order": hold["work_order"],
                        "idempotency_key": f"s2-release-{hold['minute']}"}
                if isinstance(ready.get("definition_selection"), (dict, str)):
                    args["definition_selection"] = ready["definition_selection"]
                for k in ("snapshot_fingerprint", "fingerprint"):
                    if isinstance(ready.get(k), str):
                        args["snapshot_fingerprint"] = ready[k]
                mid += 1
                r = rpc(proc, mid, "tools/call", {"name": "call_tool", "arguments": {
                    "run_id": run_id, "name": "release_order",
                    "authorization_ref": "s2-compare-decision-1",
                    "arguments": args}})
                hold_receipt = {"readiness_keys": sorted(ready.keys()),
                                 "release": r["result"]["structuredContent"]}
                hold_done = True
            after = step["event_cursor"]
            while len(events) < after:
                mid += 1
                r = rpc(proc, mid, "tools/call", {"name": "read_events",
                    "arguments": {"run_id": run_id, "after": len(events), "limit": 100}})
                page = r["result"]["structuredContent"]
                for e in page["events"]:
                    key = json.dumps(e, sort_keys=True)
                    if key in seen:
                        continue  # 按 event_id/内容去重（协议：重复交付不重不漏）
                    seen.add(key)
                    events.append(e)
        # 终态业务投影：工单状态（协议"业务结果"维度）
        mid += 1
        r = rpc(proc, mid, "tools/call", {"name": "call_tool", "arguments": {
            "run_id": run_id, "name": "get_work_order",
            "arguments": {"work_order": hold["work_order"] if hold else "WO-1"}}})
        final_order = r["result"]["structuredContent"]
        out = {
            "engine": "mom-des",
            "final_order": final_order,
            "anchor": "mom-mcp master（报告写明 SHA）",
            "seed": seed,
            "minutes": minutes,
            "run_id": run_id,
            "scenario_fingerprint": fingerprint,
            "hold_decision": hold_receipt,
            "event_count": len(events),
            "events": [{"minute": e.get("minute"), "kind": e.get("event") or e.get("kind"),
                         "payload": e.get("payload", e)} for e in events],
        }
        json.dump(out, sys.stdout, ensure_ascii=False, indent=2)
        sys.stdout.write("\n")
    finally:
        proc.kill()
        shutil.rmtree(db, ignore_errors=True)

if __name__ == "__main__":
    main()

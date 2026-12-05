// UT-DEMOCLOCK：演示时钟条的显示条件、文案与快过期判断（#755 S1-f，OPS_DESK 3.3）。
import { describe, expect, it } from "vitest";
import {
  clockLabel,
  expiringSoon,
  ratioChangeWarnings,
  realSeconds,
  shouldShowClock,
  statusLabel,
  type RunState,
} from "./demoClock";

const run = (o: Partial<RunState> = {}): RunState => ({
  world_id: "w1",
  run_id: "r1",
  profile: "demo",
  phase: "live",
  status: "playing",
  ratio: 15,
  committed_minute: 2 * 1440 + 8 * 60 + 42,
  horizon_minute: 5 * 1440,
  stop_reason: null,
  last_error: null,
  expiring_approvals: [],
  ...o,
});

describe("UT-DEMOCLOCK", () => {
  it("只在演示运行的演示段（或预热完成待开始）显示", () => {
    expect(shouldShowClock(run())).toBe(true);
    expect(shouldShowClock(run({ phase: "warmup", status: "idle" }))).toBe(true);
    expect(shouldShowClock(run({ phase: "warmup", status: "warming" }))).toBe(false);
    expect(shouldShowClock(run({ profile: "experiment" }))).toBe(false);
    expect(shouldShowClock(null)).toBe(false);
  });
  it("虚拟时间写成“第 N 天 HH:MM”（第 0 分钟 = 第 1 天 00:00）", () => {
    expect(clockLabel(0)).toBe("第 1 天 00:00");
    expect(clockLabel(2 * 1440 + 8 * 60 + 42)).toBe("第 3 天 08:42");
    expect(clockLabel(1440 + 5)).toBe("第 2 天 00:05");
  });
  it("状态与暂停原因用中文，不露英文状态码", () => {
    expect(statusLabel(run())).toBe("演示中 · 1:15");
    expect(statusLabel(run({ status: "paused", stop_reason: "user_paused" }))).toBe("已暂停 · 你暂停了");
    expect(statusLabel(run({ status: "paused", stop_reason: "host_restart" }))).toBe("已暂停 · 服务重启后已暂停");
    expect(statusLabel(run({ status: "paused", stop_reason: "source_error" }))).toBe("已暂停 · 来源不可用");
    expect(statusLabel(run({ status: "finished", stop_reason: "horizon_reached" }))).toBe("已到场景终点");
    expect(statusLabel(run({ status: "error", last_error: "来源超时" }))).toBe("出错 · 来源超时");
    expect(statusLabel(run({ phase: "warmup", status: "idle" }))).toBe("预热完成，待开始");
  });
  it("现实秒数按速度比换算；不足 60 秒才算快过期", () => {
    const a = { case_id: "c1", title: "t", expires_in_minutes: 10 };
    expect(realSeconds(a, 15)).toBe(40);
    expect(realSeconds(a, 5)).toBe(120);
    const r = run({ expiring_approvals: [a, { ...a, case_id: "c2", expires_in_minutes: 20 }] });
    expect(expiringSoon(r).map((x) => x.case_id)).toEqual(["c1"]);
  });
  it("调高速度会让卡在 60 秒内过期时给出确认名单；本来就快过期的不重复算", () => {
    const slow = { case_id: "c1", title: "t", expires_in_minutes: 10 }; // 15:40s 已快；5: 120s
    const mid = { case_id: "c2", title: "t", expires_in_minutes: 20 }; // 15:80s；30:40s
    const r = run({ ratio: 15, pending_approvals: [slow, mid] });
    expect(ratioChangeWarnings(r, 30).map((x) => x.case_id)).toEqual(["c2"]);
    expect(ratioChangeWarnings(r, 5)).toEqual([]);
  });
});

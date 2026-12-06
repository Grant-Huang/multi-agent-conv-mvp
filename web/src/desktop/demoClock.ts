// 演示时钟条的纯逻辑（#755 S1-f；设计：docs/mom/OPS_DESK.md 第 3.3 节、WORLD_ADAPTER 第 4.6 节）。
// 字段名集中在这里：#757 第 3 线答复与 #749 实际接口不同时，只改本文件的类型与 `normalizeRun`。

/** 待批准卡的过期信息（字段形状待 #757 确认）。 */
export interface ApprovalExpiry {
  case_id: string;
  title: string;
  /** 剩余虚拟分钟；现实秒数 = expires_in_minutes × 60 ÷ ratio */
  expires_in_minutes: number;
}

/** 运行状态（WORLD_ADAPTER 4.6.3 的状态字段；分钟口径待 #757 确认：这里按绝对分钟）。 */
export interface RunState {
  world_id: string;
  run_id: string;
  profile: "demo" | "experiment";
  phase: "setup" | "warmup" | "live";
  status: "idle" | "warming" | "playing" | "paused" | "finished" | "error";
  ratio: number;
  committed_minute: number;
  horizon_minute: number;
  /** 实验运行：到点自动暂停的绝对分钟（可空） */
  until_minute?: number | null;
  stop_reason: string | null;
  last_error: string | null;
  expiring_approvals: ApprovalExpiry[];
  /** 全部待批准卡（方案 A，待 #757 确认）；缺省时退回 expiring_approvals */
  pending_approvals?: ApprovalExpiry[];
}

export const RATIOS = [1, 5, 15, 30, 60] as const;

/** 快过期阈值：离过期不足现实 60 秒（OPS_DESK 3.3 第 5 条）。 */
export const EXPIRY_WARN_SECONDS = 60;

/** 只在演示运行的演示段、或预热完成待开始时显示；实验运行与真实来源都不显示。 */
export function shouldShowClock(run: RunState | null): boolean {
  if (!run || run.profile !== "demo") return false;
  return run.phase === "live" || (run.phase === "warmup" && run.status === "idle");
}

/** 虚拟分钟 → “第 N 天 HH:MM”（第 0 分钟 = 第 1 天 00:00）。 */
export function clockLabel(minute: number): string {
  const m = Math.max(0, Math.floor(minute));
  const day = Math.floor(m / 1440) + 1;
  const hh = String(Math.floor((m % 1440) / 60)).padStart(2, "0");
  const mm = String(m % 60).padStart(2, "0");
  return `第 ${day} 天 ${hh}:${mm}`;
}

const PAUSE_REASON: Record<string, string> = {
  user_paused: "你暂停了",
  host_restart: "服务重启后已暂停",
  source_error: "来源不可用",
  until_reached: "已到设定时间",
};

/** 状态文案：全部中文，不显示英文状态码。 */
export function statusLabel(run: RunState): string {
  switch (run.status) {
    case "error":
      return run.last_error ? `出错 · ${run.last_error}` : "出错";
    case "finished":
      return "已到场景终点";
    case "playing":
      return `演示中 · 1:${run.ratio}`;
    case "paused": {
      const why = run.stop_reason ? PAUSE_REASON[run.stop_reason] : undefined;
      return why ? `已暂停 · ${why}` : "已暂停";
    }
    case "idle":
      return run.phase === "warmup" ? "预热完成，待开始" : "待开始";
    default:
      return "预热中";
  }
}

/** 某张待批准卡在给定速度比下，离过期还有多少现实秒。 */
export function realSeconds(a: ApprovalExpiry, ratio: number): number {
  return (a.expires_in_minutes * 60) / ratio;
}

/** 当前速度下已经快过期的卡（服务端的 expiring_approvals 为准）。 */
export function expiringSoon(run: RunState): ApprovalExpiry[] {
  return run.expiring_approvals.filter((a) => realSeconds(a, run.ratio) < EXPIRY_WARN_SECONDS);
}

/** 调到 newRatio 后新增“60 秒内过期”的卡；本来就快过期的不重复提醒。 */
export function ratioChangeWarnings(run: RunState, newRatio: number): ApprovalExpiry[] {
  const all = run.pending_approvals ?? run.expiring_approvals;
  return all.filter(
    (a) =>
      realSeconds(a, newRatio) < EXPIRY_WARN_SECONDS &&
      realSeconds(a, run.ratio) >= EXPIRY_WARN_SECONDS,
  );
}

// 实验运行视图的纯逻辑（#755 S1-f ②；设计：docs/mom/DES_EXPERIMENT_OPS_SPLIT.md 第 2.1 节、WORLD_ADAPTER 4.6）。
// 字段口径集中在这里：#749 实际接口与 4.6.3 不同时，只改本文件的类型与 `normalizeTrend`。
// 趋势数据的形状（trend.series[].points = [分钟, 数值]）是前端按 4.6.6 的描述暂定的，待第 3 线在 #749 确认。

export type ExpRatio = number | "max";

export const EXP_RATIOS: { value: ExpRatio; label: string }[] = [
  { value: 1, label: "1:1" },
  { value: 5, label: "1:5" },
  { value: 15, label: "1:15" },
  { value: 30, label: "1:30" },
  { value: 60, label: "1:60" },
  { value: "max", label: "最快" },
];

/** 发给接口的速度比：数字原样，最快为 "max"。 */
export function ratioToWire(r: ExpRatio): ExpRatio {
  return r;
}

export type UntilCheck = { ok: true; value: number | null } | { ok: false; message: string };

/** “运行到第 T 分钟停”：空表示不设；须为大于已提交分钟、不超过场景终点的整数。 */
export function validateUntil(input: string, committed: number, horizon: number): UntilCheck {
  const text = input.trim();
  if (text === "") return { ok: true, value: null };
  const n = Number(text);
  if (!/^\d+$/.test(text) || !Number.isInteger(n) || n <= committed || n > horizon) {
    return { ok: false, message: `请填 ${committed + 1} 到 ${horizon} 之间的整数分钟，或留空` };
  }
  return { ok: true, value: n };
}

export interface TrendSeries {
  key: string;
  label: string;
  points: [number, number][];
}

/** 整理时间线里的趋势：丢掉没有点的序列，点按分钟排序；形状不对时返回空，不抛错。 */
export function normalizeTrend(trend: { series?: unknown } | undefined | null): TrendSeries[] {
  if (!trend || !Array.isArray(trend.series)) return [];
  const out: TrendSeries[] = [];
  for (const raw of trend.series as Partial<TrendSeries>[]) {
    if (!raw || typeof raw.key !== "string" || !Array.isArray(raw.points) || raw.points.length === 0) continue;
    const points = raw.points
      .filter((p): p is [number, number] => Array.isArray(p) && Number.isFinite(p[0]) && Number.isFinite(p[1]))
      .sort((a, b) => a[0] - b[0]);
    if (points.length > 0) out.push({ key: raw.key, label: raw.label ?? raw.key, points });
  }
  return out;
}

const STOP_REASON: Record<string, string> = {
  user_paused: "你暂停了",
  until_reached: "已到设定时间",
  horizon_reached: "已到场景终点",
  host_restart: "服务重启后已暂停",
  source_error: "来源不可用",
  model_mismatch: "工厂模型与来源不一致",
};

/** 实验运行的状态文案：全部中文。 */
export function expStatusLabel(run: {
  status: string;
  ratio: ExpRatio;
  stop_reason: string | null;
  last_error: string | null;
}): string {
  switch (run.status) {
    case "playing":
      return `运行中 · ${run.ratio === "max" ? "最快" : `1:${run.ratio}`}`;
    case "paused": {
      const why = run.stop_reason ? STOP_REASON[run.stop_reason] : undefined;
      return why ? `已暂停 · ${why}` : "已暂停";
    }
    case "finished":
      return "已到场景终点";
    case "error":
      return run.last_error ? `出错 · ${run.last_error}` : "出错";
    default:
      return run.stop_reason === "model_mismatch" ? `未开始 · ${STOP_REASON.model_mismatch}` : "未开始";
  }
}

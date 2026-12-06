// “DES 仿真实验 → 实验运行”视图（#755 S1-f ②；DES_EXPERIMENT_OPS_SPLIT 第 2.1 节）。
// 选好场景与种子后运行；速度比含“最快”，可随时调速；可设“运行到第 T 分钟停”；
// 过程中看设备状态、在制、产出、延误趋势；不往运营频道投递。控制接口见 WORLD_ADAPTER 4.6.3。
import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../api";
import { clockLabel, type RunState } from "./demoClock";
import {
  EXP_RATIOS,
  expStatusLabel,
  normalizeTrend,
  ratioToWire,
  validateUntil,
  type ExpRatio,
  type TrendSeries,
} from "./experimentRun";

const BACKEND = "des";

type Props = {
  factory: string;
  scenario: string;
  seed: string;
};

function newRequestId(): string {
  return `exp-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

function Sparkline({ s }: { s: TrendSeries }) {
  const w = 160;
  const h = 40;
  const xs = s.points.map((p) => p[0]);
  const ys = s.points.map((p) => p[1]);
  const x0 = Math.min(...xs);
  const x1 = Math.max(...xs);
  const y0 = Math.min(...ys);
  const y1 = Math.max(...ys);
  const sx = (x: number) => (x1 === x0 ? w / 2 : ((x - x0) / (x1 - x0)) * (w - 4) + 2);
  const sy = (y: number) => (y1 === y0 ? h / 2 : h - 2 - ((y - y0) / (y1 - y0)) * (h - 4));
  const d = s.points.map((p) => `${sx(p[0]).toFixed(1)},${sy(p[1]).toFixed(1)}`).join(" ");
  return (
    <svg
      data-testid={`exp-run-trend-${s.key}`}
      role="img"
      aria-label={`${s.label}趋势`}
      viewBox={`0 0 ${w} ${h}`}
      width={w}
      height={h}
    >
      <polyline fill="none" stroke="currentColor" strokeWidth="1.5" points={d} />
    </svg>
  );
}

export function ExperimentRunView({ scenario, seed }: Props) {
  const [run, setRun] = useState<RunState | null>(null);
  const [worldId, setWorldId] = useState<string | null>(null);
  const [runId, setRunId] = useState<string | null>(null);
  const [ratio, setRatio] = useState<ExpRatio>(60);
  const [until, setUntil] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [trend, setTrend] = useState<TrendSeries[]>([]);
  const alive = useRef(true);

  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);

  const refresh = useCallback(async () => {
    if (!worldId) return;
    try {
      const r = await api.worldRun.get(BACKEND, worldId, true);
      if (alive.current) setRun(r);
    } catch (e) {
      if (alive.current) setError(`读取运行状态失败：${String(e)}`);
    }
  }, [worldId]);

  useEffect(() => {
    if (!worldId) return;
    void refresh();
    const t = window.setInterval(() => void refresh(), 1000);
    return () => window.clearInterval(t);
  }, [worldId, refresh]);

  useEffect(() => {
    if (!runId) return;
    let cancelled = false;
    const load = () =>
      api.worldRun
        .timeline(BACKEND, runId)
        .then((r) => {
          if (!cancelled) setTrend(normalizeTrend(r.trend));
        })
        .catch(() => {
          /* 趋势暂时读不到不影响控制；保留上一次的图 */
        });
    void load();
    const t = window.setInterval(() => void load(), 2000);
    return () => {
      cancelled = true;
      window.clearInterval(t);
    };
  }, [runId]);

  const notExperiment = run !== null && run.profile !== "experiment";
  const started = run !== null && (run.status === "playing" || run.status === "paused");
  const playing = run?.status === "playing";

  /** 第一次开始时才建立仿真世界；之后复用。 */
  const ensureWorld = async (): Promise<string> => {
    if (worldId) return worldId;
    const seedNum = Number(seed);
    const b = await api.worldDes.bind({
      scenario,
      seed: Number.isFinite(seedNum) ? seedNum : 0,
      request_id: newRequestId(),
    });
    setWorldId(b.world_id);
    return b.world_id;
  };

  const sendPlay = async (wid: string, minute: number, r: ExpRatio, untilMinute: number | null) => {
    const next = await api.worldRun.play(
      BACKEND,
      {
        world_id: wid,
        expected_minute: minute,
        request_id: newRequestId(),
        ratio: ratioToWire(r),
        until_minute: untilMinute,
      },
      true,
    );
    if (alive.current) setRun(next);
  };

  const guarded = async (fn: () => Promise<void>) => {
    setBusy(true);
    setError("");
    try {
      await fn();
    } catch (e) {
      if (alive.current) setError(String(e));
    } finally {
      if (alive.current) setBusy(false);
    }
  };

  const start = () =>
    guarded(async () => {
      const wid = await ensureWorld();
      const cur = await api.worldRun.get(BACKEND, wid, true);
      setRun(cur);
      setRunId(cur.run_id);
      if (cur.profile !== "experiment") return;
      const chk = validateUntil(until, cur.committed_minute, cur.horizon_minute);
      if (!chk.ok) {
        setError(chk.message);
        return;
      }
      await sendPlay(wid, cur.committed_minute, ratio, chk.value);
    });

  const pickRatio = (r: ExpRatio) => {
    setRatio(r);
    if (!playing || !run || !worldId) return;
    void guarded(() => sendPlay(worldId, run.committed_minute, r, run.until_minute ?? null));
  };

  const toggle = () =>
    guarded(async () => {
      if (!run || !worldId) return;
      if (playing) {
        const next = await api.worldRun.pause(
          BACKEND,
          { world_id: worldId, expected_minute: run.committed_minute, request_id: newRequestId() },
          true,
        );
        if (alive.current) setRun(next);
      } else {
        await sendPlay(worldId, run.committed_minute, ratio, run.until_minute ?? null);
      }
    });

  return (
    <section className="des-panel" aria-label="实验运行" data-testid="exp-run">
      <p className="hint">不向运营频道投递；这里只看实验自己的运行与趋势。</p>
      <div data-testid="exp-run-ratios" role="group" aria-label="速度比" className="des-actions">
        {EXP_RATIOS.map((r) => (
          <button
            key={String(r.value)}
            type="button"
            className="btn small"
            data-testid={`exp-run-ratio-${r.value}`}
            aria-pressed={ratio === r.value}
            disabled={busy}
            onClick={() => pickRatio(r.value)}
          >
            {r.label}
          </button>
        ))}
      </div>
      <label className="des-field">
        运行到第几分钟停
        <input
          aria-label="运行到第几分钟停"
          data-testid="exp-run-until"
          inputMode="numeric"
          placeholder="留空则一直运行"
          value={until}
          onChange={(e) => setUntil(e.target.value)}
        />
      </label>
      <div className="des-actions">
        <button
          type="button"
          className="btn primary"
          data-testid="exp-run-start"
          disabled={busy || notExperiment || started}
          onClick={() => void start()}
        >
          开始运行
        </button>
        <button type="button" className="btn" data-testid="exp-run-toggle" disabled={busy || !started} onClick={() => void toggle()}>
          {playing ? "暂停" : "继续"}
        </button>
      </div>
      {notExperiment && (
        <p className="hint" data-testid="exp-run-not-experiment" role="status">
          当前运行不是实验运行，不能在这里控制；演示运行在运营桌面的演示时钟条控制。
        </p>
      )}
      {error && (
        <p className="alert" role="alert" data-testid="exp-run-error">
          {error}
        </p>
      )}
      {run && (
        <p>
          <span data-testid="exp-run-time">{clockLabel(run.committed_minute)}</span>
          {" · "}
          <span data-testid="exp-run-status">{expStatusLabel(run)}</span>
        </p>
      )}
      <div data-testid="exp-run-trend" aria-label="趋势">
        {trend.map((s) => (
          <figure key={s.key} style={{ margin: "4px 0" }}>
            <figcaption className="hint">{s.label}</figcaption>
            <Sparkline s={s} />
          </figure>
        ))}
      </div>
    </section>
  );
}

// 运营桌面“演示时钟条”（#755 S1-f；OPS_DESK 第 3.3 节）。
// 只在演示运行显示；每秒读一次运行状态；速度比五档、暂停/继续、快过期提醒、出错标“截至……”。
// 没有“最快”、重跑、种子、场景设置（这些在“DES 仿真实验”入口）。
import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../api";
import {
  RATIOS,
  clockLabel,
  expiringSoon,
  ratioChangeWarnings,
  realSeconds,
  shouldShowClock,
  statusLabel,
  type ApprovalExpiry,
  type RunState,
} from "./demoClock";

type Props = {
  backend: string;
  worldId: string;
  /** “去处理”：定位到对应事项 */
  onOpenCase?: (caseId: string) => void;
};

function newRequestId(): string {
  return `clock-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

export function DemoClockBar({ backend, worldId, onOpenCase }: Props) {
  const [run, setRun] = useState<RunState | null>(null);
  /** 等人确认的调速：目标速度比 + 会在 60 秒内过期的卡 */
  const [confirm, setConfirm] = useState<{ ratio: number; cards: ApprovalExpiry[] } | null>(null);
  const [actionError, setActionError] = useState("");
  const alive = useRef(true);

  const refresh = useCallback(async () => {
    try {
      const r = await api.worldRun.get(backend, worldId);
      if (alive.current) setRun(r);
    } catch {
      // 接口没上线（404）或没有运行：按“没有演示运行”处理，不显示时钟条
      if (alive.current) setRun(null);
    }
  }, [backend, worldId]);

  useEffect(() => {
    alive.current = true;
    void refresh();
    const t = window.setInterval(() => void refresh(), 1000);
    return () => {
      alive.current = false;
      window.clearInterval(t);
    };
  }, [refresh]);

  if (!run || !shouldShowClock(run)) return null;

  const send = async (fn: () => Promise<RunState>) => {
    setActionError("");
    try {
      setRun(await fn());
    } catch (e) {
      setActionError(e instanceof Error ? e.message : String(e));
      void refresh();
    }
  };
  const play = (ratio: number) =>
    send(() =>
      api.worldRun.play(backend, {
        world_id: run.world_id,
        expected_minute: run.committed_minute,
        request_id: newRequestId(),
        ratio,
      }),
    );
  const pause = () =>
    send(() =>
      api.worldRun.pause(backend, {
        world_id: run.world_id,
        expected_minute: run.committed_minute,
        request_id: newRequestId(),
      }),
    );

  const onRatio = (ratio: number) => {
    if (ratio === run.ratio && run.status === "playing") return;
    const cards = ratioChangeWarnings(run, ratio);
    if (cards.length > 0) setConfirm({ ratio, cards });
    else void play(ratio);
  };

  const playing = run.status === "playing";
  const canToggle = run.status === "playing" || run.status === "paused" || run.status === "idle";
  const toggleLabel = playing ? "暂停" : run.status === "idle" ? "开始演示" : "继续";
  const soon = expiringSoon(run);

  return (
    <section className="demo-clock" data-testid="demo-clock-bar" aria-label="演示时钟条" data-status={run.status}>
      <div className="demo-clock-row">
        <span className="demo-clock-mark">模拟 · 演示</span>
        <strong data-testid="demo-clock-time">{clockLabel(run.committed_minute)}</strong>
        <span data-testid="demo-clock-status">{statusLabel(run)}</span>
        <span className="demo-clock-ratios" role="group" aria-label="速度比">
          {RATIOS.map((n) => (
            <button
              key={n}
              type="button"
              className="ghost"
              data-testid={`demo-clock-ratio-${n}`}
              aria-pressed={run.ratio === n && run.status === "playing"}
              disabled={run.status === "finished" || run.status === "error"}
              onClick={() => onRatio(n)}
            >
              1:{n}
            </button>
          ))}
        </span>
        {canToggle && (
          <button
            type="button"
            data-testid="demo-clock-toggle"
            onClick={() => (playing ? void pause() : void play(run.ratio > 0 ? run.ratio : 1))}
          >
            {toggleLabel}
          </button>
        )}
      </div>
      {run.status === "error" && (
        <p className="demo-clock-asof" data-testid="demo-clock-asof">
          截至{clockLabel(run.committed_minute)}
        </p>
      )}
      {soon.length > 0 && (
        <div className="demo-clock-expiring" data-testid="demo-clock-expiring" role="alert">
          {soon.map((a) => (
            <p key={a.case_id}>
              提醒：待批准“{a.title}”约 {Math.max(1, Math.round(realSeconds(a, run.ratio)))} 秒后过期
              {playing && (
                <button type="button" className="ghost" onClick={() => void pause()}>
                  暂停
                </button>
              )}
              {onOpenCase && (
                <button type="button" className="ghost" onClick={() => onOpenCase(a.case_id)}>
                  去处理
                </button>
              )}
            </p>
          ))}
        </div>
      )}
      {confirm && (
        <div className="demo-clock-confirm" data-testid="demo-clock-confirm" role="alertdialog" aria-label="调速确认">
          <p>
            调到 1:{confirm.ratio} 后，以下待批准事项会在现实 60 秒内过期：
            {confirm.cards.map((c) => `“${c.title}”`).join("、")}。
          </p>
          <button
            type="button"
            onClick={() => {
              const r = confirm.ratio;
              setConfirm(null);
              void play(r);
            }}
          >
            仍然调速
          </button>
          <button type="button" className="ghost" onClick={() => setConfirm(null)}>
            取消
          </button>
        </div>
      )}
      {actionError && (
        <p className="error" data-testid="demo-clock-error">
          {actionError}
        </p>
      )}
    </section>
  );
}

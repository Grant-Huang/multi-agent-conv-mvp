import { useEffect, useRef, useState } from "react";
import { api, type DesktopHandoffDto, type DesktopVoiceSessionDto } from "../api";

type Props = {
  taskId: string;
};

export function HandoffMockPanel({ taskId }: Props) {
  const [s, setS] = useState<DesktopHandoffDto | null>(null);
  const [phoneDraft, setPhoneDraft] = useState("");
  const [desktopDraft, setDesktopDraft] = useState("");
  const [peerVoice, setPeerVoice] = useState<DesktopVoiceSessionDto | null>(null);
  const [error, setError] = useState<string | null>(null);

  // 用户每编辑一次草稿就加 1。读取请求发出时记下当时的值，响应回来时若已变化，说明用户在等待期间
  // 又输入了，这份响应里的草稿已是旧的，不能覆盖输入框（#605：E2E-ADD01-02 的真实原因）。
  const editSeq = useRef({ phone: 0, desktop: 0 });

  const apply = (next: DesktopHandoffDto, issuedAt?: { phone: number; desktop: number }) => {
    setS(next);
    if (!issuedAt || issuedAt.phone === editSeq.current.phone) setPhoneDraft(next.phone_text);
    if (!issuedAt || issuedAt.desktop === editSeq.current.desktop) setDesktopDraft(next.desktop_text);
    setError(null);
  };

  const run = (p: Promise<{ handoff: DesktopHandoffDto }>) => {
    void p.then((r) => apply(r.handoff)).catch((e: Error) => setError(e.message));
  };

  const refreshPeerVoice = () => {
    void api
      .desktopVoiceGet(taskId)
      .then((r) => setPeerVoice(r.session))
      .catch((e: Error) => setError(e.message));
  };

  const refreshAll = () => {
    const issuedAt = { ...editSeq.current };
    void api
      .desktopHandoffGet(taskId)
      .then((r) => {
        apply(r.handoff, issuedAt);
        refreshPeerVoice();
      })
      .catch((e: Error) => setError(e.message));
  };

  useEffect(() => {
    let cancelled = false;
    const issuedAt = { ...editSeq.current };
    // 挂载只 GET，不 reset——双 context 桌面续接依赖手机侧已写状态
    api
      .desktopHandoffGet(taskId)
      .then((r) => {
        if (cancelled) return;
        apply(r.handoff, issuedAt);
        return api.desktopVoiceGet(taskId);
      })
      .then((r) => {
        if (!cancelled && r) setPeerVoice(r.session);
      })
      .catch((e: Error) => {
        if (!cancelled) setError(e.message);
      });
    return () => {
      cancelled = true;
    };
  }, [taskId]);

  if (!s) {
    return (
      <div className="handoff-mock" data-testid="handoff-mock-panel">
        <p className="muted">加载跨端状态…</p>
        {error && (
          <p className="evidence-error" role="alert">
            {error}
          </p>
        )}
      </div>
    );
  }

  const peerText =
    s.voice_shared && peerVoice?.final_text
      ? peerVoice.final_text
      : "未授权不共享";
  const peerLink =
    s.voice_shared && peerVoice?.linked_task_id
      ? peerVoice.linked_task_id
      : "—";

  return (
    <div className="handoff-mock" data-testid="handoff-mock-panel">
      <h3>跨端续接（fixture）</h3>
      <dl className="evidence-dl">
        <dt>Task</dt>
        <dd data-testid="handoff-task">{s.task_id}</dd>
        <dt>Run</dt>
        <dd data-testid="handoff-run">{s.run_id}</dd>
        <dt>阅读锚点</dt>
        <dd data-testid="handoff-anchor">{s.read_message_id}</dd>
        <dt>冲突</dt>
        <dd data-testid="handoff-conflict">{s.conflict ? "有" : "无"}</dd>
        <dt>选用</dt>
        <dd data-testid="handoff-chosen">{s.chosen ?? "—"}</dd>
        <dt>语音转写共享</dt>
        <dd data-testid="handoff-voice-shared">
          {s.voice_shared ? "共享中" : "未授权不共享"}
        </dd>
        <dt>对端转写</dt>
        <dd data-testid="handoff-peer-voice">{peerText}</dd>
        <dt>对端关联</dt>
        <dd data-testid="handoff-peer-link">{peerLink}</dd>
      </dl>
      {error && (
        <p className="evidence-error" role="alert">
          {error}
        </p>
      )}
      <label className="settings-field">
        手机草稿
        <input
          data-testid="handoff-phone"
          value={phoneDraft}
          onChange={(e) => {
            const text = e.target.value;
            editSeq.current.phone += 1;
            setPhoneDraft(text);
            void api
              .desktopHandoffDraft(taskId, "phone", text)
              .then((r) => {
                setS(r.handoff);
                setDesktopDraft(r.handoff.desktop_text);
                setError(null);
              })
              .catch((err: Error) => setError(err.message));
          }}
        />
      </label>
      <label className="settings-field">
        桌面草稿
        <input
          data-testid="handoff-desktop"
          value={desktopDraft}
          onChange={(e) => {
            const text = e.target.value;
            editSeq.current.desktop += 1;
            setDesktopDraft(text);
            void api
              .desktopHandoffDraft(taskId, "desktop", text)
              .then((r) => {
                setS(r.handoff);
                setPhoneDraft(r.handoff.phone_text);
                setError(null);
              })
              .catch((err: Error) => setError(err.message));
          }}
        />
      </label>
      <p className="muted">
        手机 v{s.phone_version} · 桌面 v{s.desktop_version}
      </p>
      <div className="settings-actions">
        <button
          type="button"
          className="btn small"
          data-testid="handoff-reset"
          onClick={() => run(api.desktopHandoffReset(taskId))}
        >
          重置
        </button>
        <button
          type="button"
          className="btn small"
          data-testid="handoff-refresh"
          onClick={() => refreshAll()}
        >
          刷新跨端
        </button>
        <button
          type="button"
          className="btn small"
          data-testid="handoff-choose-phone"
          disabled={!s.conflict}
          onClick={() => run(api.desktopHandoffResolve(taskId, "phone"))}
        >
          采用手机稿
        </button>
        <button
          type="button"
          className="btn small"
          data-testid="handoff-choose-desktop"
          disabled={!s.conflict}
          onClick={() => run(api.desktopHandoffResolve(taskId, "desktop"))}
        >
          采用桌面稿
        </button>
        <button
          type="button"
          className="btn small"
          data-testid="handoff-voice-share"
          aria-pressed={s.voice_shared}
          onClick={() => {
            void api
              .desktopHandoffShareVoice(taskId, !s.voice_shared)
              .then((r) => {
                apply(r.handoff);
                refreshPeerVoice();
              })
              .catch((e: Error) => setError(e.message));
          }}
        >
          {s.voice_shared ? "关闭转写共享" : "授权转写共享"}
        </button>
      </div>
    </div>
  );
}

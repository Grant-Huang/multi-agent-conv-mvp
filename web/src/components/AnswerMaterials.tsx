// 「本次参考了」（#347 / #534，CH-G1 可说明性）：助手回答下方可展开，列出这次回答用到的记忆与资料。
// 只显示元信息（层、标题、时间、状态），不显示正文；没有来源或加载失败都要明确说明，不假装有来源（CH-P3）。
import { useState } from "react";
import { api } from "../api";
import type { AnswerMaterialItem } from "../bindings/AnswerMaterialItem";

/** 层的白话名称（接口返回 L1～L5 / 风格） */
const LAYER_LABEL: Record<string, string> = {
  L1: "会话摘要",
  L2: "历史消息",
  L3: "记忆",
  L4: "组织资料",
  L5: "发现",
  风格: "表达风格",
};

/** 记忆现状徽标：active 不显示；撤回 / 过期的条目保留并标注（可说明性） */
const STATUS_LABEL: Record<string, string> = {
  revoked: "已撤回",
  expired: "已过期",
  missing: "已不存在",
};

type State = { kind: "idle" } | { kind: "loading" } | { kind: "ok"; items: AnswerMaterialItem[] } | { kind: "none" } | { kind: "error"; message: string };

export function AnswerMaterials({ messageId }: { messageId: string }) {
  const [open, setOpen] = useState(false);
  const [state, setState] = useState<State>({ kind: "idle" });

  const toggle = () => {
    const next = !open;
    setOpen(next);
    // 展开时才读（按需，不给每条消息都发请求）；已读到的不重复读
    if (next && (state.kind === "idle" || state.kind === "error")) {
      setState({ kind: "loading" });
      api
        .answerMaterials(messageId)
        .then((r) => setState({ kind: "ok", items: r.materials }))
        .catch((e: Error & { status?: number }) =>
          // 接口对“不是回答 / 非本人会话”一律 404：界面如实说没有记录，而不是显示成错误或空白
          setState(e.status === 404 ? { kind: "none" } : { kind: "error", message: e.message }),
        );
    }
  };

  return (
    <div className="msg-materials-wrap">
      <button
        type="button"
        className="msg-materials-toggle"
        data-testid="msg-materials-toggle"
        aria-expanded={open}
        onClick={toggle}
      >
        本次参考了
      </button>
      {open && (
        <div className="msg-materials" data-testid="msg-materials">
          {state.kind === "loading" && <p className="muted">读取中…</p>}
          {state.kind === "none" && <p className="muted">这条回答没有记录参考来源。</p>}
          {state.kind === "error" && (
            <p className="bad-text" role="alert">
              读取失败：{state.message}
            </p>
          )}
          {state.kind === "ok" && state.items.length === 0 && (
            <p className="muted">这次回答没有用到记忆或历史资料。</p>
          )}
          {state.kind === "ok" && state.items.length > 0 && (
            <ul>
              {state.items.map((m) => (
                <li key={`${m.layer}-${m.source_id}`} data-testid="material-item">
                  <span className="material-layer">{LAYER_LABEL[m.layer] ?? m.layer}</span> {m.title}
                  {m.at && <span className="muted"> · {m.at.slice(0, 10)}</span>}
                  {STATUS_LABEL[m.status] && <span className="material-badge">{STATUS_LABEL[m.status]}</span>}
                  {m.unverified && <span className="material-badge">待核实</span>}
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </div>
  );
}

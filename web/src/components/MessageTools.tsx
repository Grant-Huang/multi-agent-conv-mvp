// 本人历史消息的「更正」与「删除」入口（UXFIX-S，#347；CH-G5）。
// - 删除：两步确认后真删除，之后检索与引用都不再出现；
// - 更正：只加注记，不改写原文（决策 2026-11-26-memory-layers-and-history 第 6 节）。
// 入口只给本人（role=user）、非任务、非卡片的消息；后端 #515 尚不过滤说话人，界面先自限。
import { useState } from "react";
import { api } from "../api";
import { ConfirmButton } from "./ConfirmButton";
import { IconEdit, IconTrash } from "./icons";

export function MessageTools(props: { messageId: string; initialCorrection?: string | null; onDeleted: () => void }) {
  const { messageId, initialCorrection, onDeleted } = props;
  const [editing, setEditing] = useState(false);
  const [note, setNote] = useState("");
  // 初始值来自服务端（消息列表带出的更正）；刷新后不丢，保存新注记后以最新为准
  const [saved, setSaved] = useState<string | null>(initialCorrection ?? null);
  const [error, setError] = useState<string | null>(null);

  const save = async () => {
    const text = note.trim();
    if (!text) return;
    try {
      const r = await api.correctMessage(messageId, text);
      setSaved(r.note);
      setEditing(false);
      setError(null);
    } catch (e) {
      setError(e instanceof Error ? e.message : "更正失败");
    }
  };
  const remove = async () => {
    try {
      await api.deleteMessage(messageId);
      onDeleted();
    } catch (e) {
      setError(e instanceof Error ? e.message : "删除失败");
    }
  };

  return (
    <div className="msg-tools-wrap">
      {saved && (
        <div className="msg-correction" data-testid="msg-correction">
          更正：{saved}
        </div>
      )}
      {editing && (
        <div className="msg-correct-form">
          <input
            data-testid="msg-correct-input"
            aria-label="更正内容"
            value={note}
            onChange={(e) => setNote(e.target.value)}
            placeholder="补充更正（原文不会被改写）"
          />
          <button type="button" className="btn small" data-testid="msg-correct-save" onClick={save} disabled={!note.trim()}>
            保存
          </button>
          <button type="button" className="btn small" onClick={() => setEditing(false)}>
            取消
          </button>
        </div>
      )}
      {error && <div className="msg-tools-error" role="alert">{error}</div>}
      <div className="msg-tools">
        <button
          type="button"
          className="btn small msg-tool"
          data-testid="msg-correct"
          onClick={() => {
            setNote(saved ?? "");
            setEditing(true);
          }}
        >
          <IconEdit size={12} /> 更正
        </button>
        <ConfirmButton
          label="删除"
          confirmLabel="确认删除"
          className="btn small msg-tool"
          onConfirm={remove}
          testId="msg-delete"
          icon={<IconTrash size={12} />}
        />
      </div>
    </div>
  );
}

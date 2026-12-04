import { useEffect, useState } from "react";
import { api, type DesktopAssistantMessageDto } from "../api";

/** UXFIX-H（INTENT-015）：委派任务终结通知（客户端生成，按任务去重，带“查看结果”） */
export type TaskNotice = { taskId: string; title: string; status: string };

type Props = {
  taskNotices?: TaskNotice[];
  onOpenNotice?: (taskId: string) => void;
  /** 未读数变化时上报（首页「为你关注」栏标题的角标用，#596 U-09） */
  onUnreadChange?: (n: number) => void;
  /** 消息总条数（含任务完成通知）变化时上报，用于判断栏是否为空 */
  onCountChange?: (n: number) => void;
};

/** 把 RFC3339 时间转成本地的“月-日 时:分”；空串或解析失败返回空串（不显示） */
function shortTime(iso?: string): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const p2 = (n: number) => String(n).padStart(2, "0");
  return `${p2(d.getMonth() + 1)}-${p2(d.getDate())} ${p2(d.getHours())}:${p2(d.getMinutes())}`;
}

/** 助理消息已读跨端（T-73）：服务夹具权威；双端同未读。 */
export function AssistantReadPanel({ taskNotices = [], onOpenNotice, onUnreadChange, onCountChange }: Props) {
  const [items, setItems] = useState<DesktopAssistantMessageDto[]>([]);
  const [unread, setUnread] = useState(0);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const refresh = async () => {
    const r = await api.desktopAssistantMessagesList();
    setItems(r.items);
    setUnread(r.unread_count);
    onUnreadChange?.(r.unread_count);
    setErr(null);
  };

  useEffect(() => {
    void refresh().catch((e) => setErr(String(e)));
    // 跨设备已读同步：轻量轮询（服务端权威）
    const t = setInterval(() => void refresh().catch(() => {}), 5_000);
    return () => clearInterval(t);
  }, []);

  // 消息/通知条数变化即上报（不依赖轮询时机，避免读到旧值）
  useEffect(() => {
    onCountChange?.(items.length + taskNotices.length);
  }, [items.length, taskNotices.length, onCountChange]);

  const markRead = async (ids: string[]) => {
    setBusy(true);
    setErr(null);
    try {
      await api.desktopAssistantMessagesRead(ids);
      await refresh();
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="asst-read-root" data-testid="asst-read-root">
      <div className="asst-read-head">
        <span className="muted">助理消息</span>
        <span className="muted" data-testid="asst-read-unread">
          未读 {unread}
        </span>
      </div>
      <ul className="asst-read-list" data-testid="asst-read-list">
        {taskNotices.map((n) => (
          <li key={`notice-${n.taskId}`} className="asst-read-item" data-testid="task-notice">
            <span className="muted">{n.status} · 普通优先级</span>
            <strong>{n.title}</strong>
            <span className="muted">任务 {n.taskId}</span>
            {onOpenNotice && (
              <button
                type="button"
                className="btn small"
                data-testid="task-notice-open"
                onClick={() => onOpenNotice(n.taskId)}
              >
                查看结果
              </button>
            )}
          </li>
        ))}
        {items.map((it) => (
          <li
            key={it.id}
            className={`asst-read-item${it.read ? " is-read" : ""}`}
            data-testid={`asst-read-item-${it.id}`}
            data-read={it.read ? "1" : "0"}
            data-msg-id={it.id}
          >
            <strong>{it.title}</strong>
            {/* #577：专业 Agent 署名（宪章 CH-P2）；系统消息 source 为空，不显示 */}
            {it.source && (
              <span className="muted" data-testid={`asst-read-source-${it.id}`}>
                来自 {it.source}
              </span>
            )}
            {shortTime(it.created_at) && (
              <span className="muted" data-testid={`asst-read-time-${it.id}`}>
                {shortTime(it.created_at)}
              </span>
            )}
            <span className="muted">{it.body}</span>
            {/* 关联任务：能打开时给入口（复用任务完成通知的打开方式） */}
            {it.task_id && onOpenNotice && (
              <button
                type="button"
                className="btn small"
                data-testid={`asst-read-task-${it.id}`}
                onClick={() => onOpenNotice(it.task_id as string)}
              >
                查看任务
              </button>
            )}
            <span className="muted" data-testid={`asst-read-flag-${it.id}`}>
              {it.read ? "已读" : "未读"}
            </span>
            {!it.read && (
              <button
                type="button"
                className="btn small"
                data-testid={`asst-read-mark-${it.id}`}
                disabled={busy}
                onClick={() => void markRead([it.id])}
              >
                标记已读
              </button>
            )}
          </li>
        ))}
      </ul>
      {err && (
        <p className="error" data-testid="asst-read-error">
          {err}
        </p>
      )}
    </div>
  );
}

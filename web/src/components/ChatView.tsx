// 对话区：消息列表 + 输入框（Enter 发送，Shift+Enter 换行）
import { memo, useCallback, useEffect, useRef, useState } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import type { AgentSignature } from "../bindings/AgentSignature";
import type { AgentCard } from "../bindings/AgentCard";
import type { Message } from "../bindings/Message";
import { api } from "../api";
import type { ChatCard } from "../bindings/ChatCard";

/** 对话区的消息：原有消息，可选带一张卡片（AG.4；旧数据和旧调用方没有 card） */
export type ChatMessageItem = Message & {
  card?: ChatCard | null;
  correction?: string | null;
  /** 指名回合（或委派回复）的回答者署名（#590 M2；空 = 没有署名） */
  answered_by?: AgentSignature | null;
};

/** 发送失败时 App 交回的信息：@ 指名失败（不存在 / 歧义）带可指名候选，形如「id（名称）」（#590 M1） */
export type SendFailure = { message: string; candidates: string[] };

/** 光标前正在输入的 @ 记号：返回 @ 的位置与其后的过滤词；不在输入 @ 时返回 null。
 *  口径与后端一致：`@` 在开头或空白之后，token 到空白为止（docs/agent-mention-routing.md 第 4 节）。 */
export function activeMention(text: string, caret: number): { start: number; query: string } | null {
  const m = /(^|\s)@([^\s@]*)$/.exec(text.slice(0, caret));
  if (!m) return null;
  return { start: caret - m[2].length - 1, query: m[2] };
}

/** 从候选「id（名称）」里取 agent_id */
export function candidateId(c: string): string {
  const i = c.indexOf("（");
  return i < 0 ? c : c.slice(0, i);
}
import type { TaskRecord } from "../bindings/TaskRecord";
import { shouldShowArtifactList } from "../artifacts";
import { taskStatusLine } from "../labels";
import { ApprovalInfo } from "./ApprovalInfo";
import { ArtifactList } from "./ArtifactList";
import { ConfirmButton } from "./ConfirmButton";
import { TaskTicker } from "./TaskTicker";
import { MessageTools } from "./MessageTools";
import { AnswerMaterials } from "./AnswerMaterials";
import { ChatCardView } from "./ChatCards";
import { loadReadAnchor, saveReadAnchor } from "../desktop/readAnchorStore";

/** 对话里可以直接对任务做的操作（批准 / 验收 / 取消），由 App 执行并负责刷新 */
export type TaskActionKind = "approve" | "accept_review" | "reject_review" | "cancel";

const EMPTY_LINES: string[] = [];

/** 空会话时的示例：点击后填入输入框，而不是只当作说明文字 */
const EXAMPLES = [
  "你好，介绍一下你能做什么",
  "帮我算一下 (1280 * 0.85 + 36) / 12",
  "写一份关于本地小模型选型的简短报告，保存成 Markdown",
  "在代码目录里写一个 Python 的斐波那契函数并附带测试",
];

/** 助手回复按 Markdown 渲染（react-markdown 默认不渲染原始 HTML） */
const MessageRow = memo(function MessageRow(props: {
  m: ChatMessageItem;
  /** 卡片上的操作完成后重新读取消息（AG.4） */
  onCardChanged?: () => void;
  /** 任务的最后一条消息：显示状态、操作和产物 */
  task: TaskRecord | null;
  /** 任务的第一条消息（简短回复）：走马灯挂在这里，最终正文在它之后 */
  tickerTask: TaskRecord | null;
  rank: number | null;
  lines: string[];
  busy: boolean;
  onAct?: (kind: TaskActionKind, taskId: string) => void;
}) {
  const { m, task, tickerTask, rank, lines, busy, onAct, onCardChanged } = props;
  // 有进度或仍在运行时才显示走马灯；没有任务的消息不显示
  // 失败任务也显示走马灯：失败原因就是历史的最后一行
  const showTicker = !!tickerTask && (isRunning(tickerTask) || lines.length > 0 || tickerTask.status === "FAILED");
  return (
    <div
      className={`msg ${m.role}`}
      data-message-id={m.id}
      data-testid={
        m.card?.type === "ops_case"
          ? "ops-card"
          : m.card?.type === "ops_summary"
            ? "ops-summary"
            : m.card?.type === "introspection"
              ? "intro-msg"
              : undefined
      }
    >
      <div className={m.role === "user" ? "bubble" : "bubble md"}>
        {/* 运营频道的卡片消息：正文只是给人和模型的一句说明，界面只显示卡片 */}
        {m.card?.type === "ops_case" || m.card?.type === "ops_summary" ? null : m.role === "user" ? m.content : <MarkdownText text={m.content} />}
        {/* AG.4：对话里的卡片（确认 / 选择 / 引导 / 结果 / 发现） */}
        {m.card && (
          <ChatCardView card={m.card} conversationId={m.conversation_id} onChanged={() => onCardChanged?.()} />
        )}
        {/* #577 M3：指名 / 委派回复的署名（CH-P2：谁在回答要看得见） */}
        {m.role !== "user" && m.answered_by && (
          <div className="answered-by muted" data-testid="answered-by" data-agent-id={m.answered_by.agent_id}>
            由 {m.answered_by.agent_name} 回答
          </div>
        )}
        {/* UXFIX-S（#347）：仅本人、非任务、非卡片的消息提供更正 / 删除；删除后整体刷新 */}
        {m.role === "user" && !m.task_id && !m.card && (
          <MessageTools messageId={m.id} initialCorrection={m.correction} onDeleted={() => onCardChanged?.()} />
        )}
        {showTicker && tickerTask && (
          <TaskTicker lines={lines} running={isRunning(tickerTask)} failed={tickerTask.status === "FAILED"} />
        )}
        {task && (
          <div className="task-live">
            {/* 失败时状态已并入走马灯历史的最后一行，不再单独显示"失败"行 */}
            {task.status !== "FAILED" && (
              <div className={`task-status s-${task.status.toLowerCase()}`}>{taskStatusLine(task, rank)}</div>
            )}
            {/* 等待批准：直接在对话里给出操作，不需要去右侧面板找 */}
            {/* 批准前先说明会交给谁、预计用什么、为什么要批 */}
            {task.status === "NEEDS_HUMAN" && !task.result && <ApprovalInfo task={task} />}
            {task.status === "NEEDS_HUMAN" && !task.result && onAct && (
              <div className="task-actions">
                <button type="button" className="btn primary small" disabled={busy} onClick={() => onAct("approve", task.id)}>
                  批准执行
                </button>
                <ConfirmButton
                  label="取消"
                  confirmLabel="确认取消"
                  disabled={busy}
                  onConfirm={() => onAct("cancel", task.id)}
                />
              </div>
            )}
            {/* 审查后待验收：判定通过 / 不通过（WP2） */}
            {task.status === "NEEDS_HUMAN" && !!task.result && onAct && (
              <div className="task-actions">
                <button type="button" className="btn primary small" disabled={busy} onClick={() => onAct("accept_review", task.id)}>
                  判定通过
                </button>
                <ConfirmButton
                  label="判定不通过"
                  confirmLabel="确认退回"
                  disabled={busy}
                  onConfirm={() => onAct("reject_review", task.id)}
                />
                <ConfirmButton
                  label="取消"
                  confirmLabel="确认取消"
                  disabled={busy}
                  onConfirm={() => onAct("cancel", task.id)}
                />
              </div>
            )}
            {isRunning(task) && onAct && (
              <div className="task-actions">
                <ConfirmButton
                  label="取消任务"
                  confirmLabel="确认取消"
                  disabled={busy}
                  onConfirm={() => onAct("cancel", task.id)}
                />
              </div>
            )}
            {task.result && shouldShowArtifactList(task) && (
              <ArtifactList artifacts={task.result.artifacts} summary={task.result.summary} />
            )}
          </div>
        )}
      </div>
      {/* #347 / #534：助手的普通回答（非任务、非卡片）下方可展开「本次参考了」；在气泡之外，不属于回复正文 */}
      {m.role === "assistant" && !m.task_id && !m.card && <AnswerMaterials messageId={m.id} />}
    </div>
  );
}, (a, b) => a.m.id === b.m.id && a.m.content === b.m.content && a.m.role === b.m.role
  // 卡片状态会变（例如确认卡变为已确认），也要比较
  && JSON.stringify(a.m.card) === JSON.stringify(b.m.card)
  && a.task?.status === b.task?.status && a.rank === b.rank && a.lines === b.lines && a.busy === b.busy
  && a.onAct === b.onAct
  && a.tickerTask?.id === b.tickerTask?.id && a.tickerTask?.status === b.tickerTask?.status
  && artifactStamp(a.task) === artifactStamp(b.task));

/** 运行中（可取消）：待批准的任务不算运行中，它的取消按钮已由"待批准"分支提供，避免重复 */
function isRunning(task: TaskRecord): boolean {
  return !["COMPLETED", "FAILED", "CANCELLED", "NEEDS_HUMAN"].includes(task.status);
}

function artifactStamp(task: TaskRecord | null): string {
  if (!task?.result) return "";
  return `${task.result.summary.length}|${task.result.errors.length}|${task.result.artifacts.map((a) => `${a.kind}:${a.name}:${a.content.length}`).join("|")}`;
}

/**
 * 失败任务：历史末尾的"任务结束：FAILED"换成失败原因本身，原因并入历史，不再单独显示。
 * 没有终态行时直接追加；非失败任务原样返回。
 */
function withFailure(lines: string[], task: TaskRecord): string[] {
  const errors = task.result?.errors ?? [];
  if (task.status !== "FAILED" || errors.length === 0) return lines;
  const reason = errors.join("；");
  if (lines.at(-1)?.startsWith("任务结束")) return [...lines.slice(0, -1), reason];
  return [...lines, reason];
}

function queueRank(task: TaskRecord, tasks: TaskRecord[]): number | null {
  if (task.status !== "QUEUED") return null;
  const queued = tasks
    .filter((t) => t.role === task.role && t.status === "QUEUED")
    .sort((a, b) => a.created_at.localeCompare(b.created_at) || a.id.localeCompare(b.id));
  const i = queued.findIndex((t) => t.id === task.id);
  return i < 0 ? null : i + 1;
}

function MarkdownText(props: { text: string }) {
  return (
    <Markdown
      remarkPlugins={[remarkGfm]}
      components={{
        a: ({ node: _node, ...rest }) => <a {...rest} target="_blank" rel="noopener noreferrer" />,
      }}
    >
      {props.text}
    </Markdown>
  );
}

/** 等待回复时显示已等待的秒数；等待较久时提示可能在排队，避免用户以为卡死 */
function Thinking() {
  const [secs, setSecs] = useState(0);
  useEffect(() => {
    const started = Date.now();
    const t = setInterval(() => setSecs(Math.floor((Date.now() - started) / 1000)), 1000);
    return () => clearInterval(t);
  }, []);
  return (
    <div className="bubble thinking" role="status">
      正在等待回复…（已等 {secs} 秒）
      {secs >= 20 && <div className="thinking-hint">模型可能正在处理其他请求，请稍候。</div>}
    </div>
  );
}

export function ChatView(props: {
  messages: ChatMessageItem[];
  /** 当前会话；用于阅读锚点按 Conversation 隔离（A2.1） */
  conversationId?: string | null;
  /** 卡片上的操作完成后重新读取消息（AG.4） */
  onRefresh?: () => void;
  onSend: (text: string) => Promise<SendFailure | void>;
  /** 正在流式生成的回答（最终消息到达后不再显示） */
  streaming: { id: string; text: string } | null;
  tasks?: TaskRecord[];
  /** 每个任务的进度历史（按时间顺序），用来做进度条和展开查看 */
  notes?: Record<string, string[]>;
  /** 批准 / 取消任务；由 App 调用接口并刷新 */
  onTaskAction?: (kind: TaskActionKind, taskId: string) => Promise<void>;
  /** 输入区焦点变化（A5.1 Attention：输入中不抢焦点） */
  onComposerFocusChange?: (focused: boolean) => void;
}) {
  const { messages, onSend, conversationId } = props;
  const tasks = props.tasks ?? [];
  const notes = props.notes ?? {};
  const streaming = props.streaming && !messages.some((m) => m.id === props.streaming!.id) ? props.streaming : null;
  const [text, setText] = useState("");
  // #577 M3：@ 指名选择器。候选来自助手列表（首次输入 @ 时才取），选中插入 agent_id
  const [caret, setCaret] = useState(0);
  const [mentionable, setMentionable] = useState<AgentCard[] | null>(null);
  const [pick, setPick] = useState(0);
  const [pickClosed, setPickClosed] = useState(false);
  const [mentionFail, setMentionFail] = useState<SendFailure | null>(null);
  const [sending, setSending] = useState(false);
  const [busyTask, setBusyTask] = useState<string | null>(null);
  const bottomRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const restoredFor = useRef<string | null>(null);
  const stickBottom = useRef(true);
  const saveTimer = useRef(0);

  useEffect(() => {
    restoredFor.current = null;
    stickBottom.current = true;
  }, [conversationId]);

  // 恢复锚点；无锚点或消息已失效则滚到最新（DESIGN §3）
  useEffect(() => {
    const root = listRef.current;
    if (!root || !conversationId || messages.length === 0) return;
    if (restoredFor.current === conversationId) {
      if (stickBottom.current) bottomRef.current?.scrollIntoView({ behavior: "smooth" });
      return;
    }
    const anchor = loadReadAnchor(conversationId);
    const apply = () => {
      restoredFor.current = conversationId;
      if (anchor) {
        const el = root.querySelector(`[data-message-id="${CSS.escape(anchor.messageId)}"]`) as HTMLElement | null;
        if (el) {
          stickBottom.current = false;
          const rel = el.getBoundingClientRect().top - root.getBoundingClientRect().top + root.scrollTop;
          root.scrollTop = Math.max(0, rel - anchor.offsetPx);
          return;
        }
      }
      stickBottom.current = true;
      bottomRef.current?.scrollIntoView({ behavior: "auto" });
    };
    // 等布局完成再恢复，避免首帧位置为 0
    requestAnimationFrame(() => requestAnimationFrame(apply));
  }, [conversationId, messages.length, sending, streaming?.text.length]);

  const persistAnchor = useCallback(() => {
    const root = listRef.current;
    if (!root || !conversationId) return;
    const rootTop = root.getBoundingClientRect().top;
    const nodes = Array.from(root.querySelectorAll<HTMLElement>("[data-message-id]"));
    for (const el of nodes) {
      const rel = el.getBoundingClientRect().top - rootTop + root.scrollTop;
      if (rel + el.offsetHeight > root.scrollTop + 1) {
        const id = el.getAttribute("data-message-id") || "";
        if (id) saveReadAnchor(conversationId, { messageId: id, offsetPx: rel - root.scrollTop });
        break;
      }
    }
    stickBottom.current = root.scrollHeight - root.scrollTop - root.clientHeight < 80;
  }, [conversationId]);

  useEffect(() => {
    const root = listRef.current;
    if (!root) return;
    const onScroll = () => {
      window.clearTimeout(saveTimer.current);
      saveTimer.current = window.setTimeout(persistAnchor, 50);
    };
    root.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      root.removeEventListener("scroll", onScroll);
      window.clearTimeout(saveTimer.current);
    };
  }, [persistAnchor]);

  const submit = async () => {
    const t = text.trim();
    if (!t || sending) return;
    setText("");
    setMentionFail(null);
    setSending(true);
    try {
      const failure = await onSend(t);
      // @ 指名失败：回合没有落消息，原文放回输入框，并提示可指名的助手（CH-P3，不静默回退）
      if (failure) {
        setText(t);
        setMentionFail(failure);
      }
    } finally {
      setSending(false);
    }
  };

  // 光标前的 @ 记号与候选（只列已启用的助手；按 id / 名称包含过滤）
  const mention = activeMention(text, caret);
  useEffect(() => {
    if (mention && mentionable === null) api.agents().then(setMentionable).catch(() => setMentionable([]));
  }, [mention, mentionable]);
  const options = mention
    ? (mentionable ?? []).filter(
        (a) => a.enabled && (a.id.toLowerCase().includes(mention.query.toLowerCase()) || a.name.toLowerCase().includes(mention.query.toLowerCase())),
      )
    : [];
  const pickerOpen = !!mention && !pickClosed && options.length > 0;
  /** 把当前 @ 记号替换为 `@agent_id `（agent_id 是指名的唯一口径） */
  const insertMention = (id: string, at?: { start: number; end: number }) => {
    const start = at?.start ?? mention!.start;
    const end = at?.end ?? caret;
    const next = `${text.slice(0, start)}@${id} ${text.slice(end)}`;
    setText(next);
    setMentionFail(null);
    const pos = start + id.length + 2;
    setCaret(pos);
    requestAnimationFrame(() => {
      inputRef.current?.focus();
      inputRef.current?.setSelectionRange(pos, pos);
    });
  };

  // 通过 ref 读取最新的回调，使 act 的引用保持稳定，memo 才能跳过无关行的重渲染
  const actionRef = useRef(props.onTaskAction);
  actionRef.current = props.onTaskAction;
  const act = useCallback(async (kind: TaskActionKind, taskId: string) => {
    if (!actionRef.current) return;
    setBusyTask(taskId);
    try {
      await actionRef.current(kind, taskId);
    } finally {
      setBusyTask(null);
    }
  }, []);

  // 同一个任务只在它的最后一条消息旁显示状态，避免重复
  const latest = new Map<string, string>();
  for (const m of messages) if (m.task_id) latest.set(m.task_id, m.id);
  // 走马灯挂在任务的第一条消息（简短回复）下面，最终正文在它之后
  const first = new Map<string, string>();
  for (const m of messages) if (m.task_id && !first.has(m.task_id)) first.set(m.task_id, m.id);

  return (
    <div className="chat">
      <div className="messages" ref={listRef} data-testid="chat-messages">
        {messages.length === 0 && (
          <div className="empty">
            <h2>试试这些</h2>
            <ul className="examples">
              {EXAMPLES.map((ex) => (
                <li key={ex}>
                  <button
                    type="button"
                    onClick={() => {
                      setText(ex);
                      inputRef.current?.focus();
                    }}
                  >
                    {ex}
                  </button>
                </li>
              ))}
            </ul>
          </div>
        )}
        {messages.map((m) => {
          const tid = m.task_id;
          const owner = tid ? tasks.find((t) => t.id === tid) ?? null : null;
          const task = owner && tid && latest.get(tid) === m.id ? owner : null;
          const tickerTask = owner && tid && first.get(tid) === m.id ? owner : null;
          return (
            <MessageRow
              key={m.id}
              m={m}
              task={task}
              tickerTask={tickerTask}
              rank={task ? queueRank(task, tasks) : null}
              lines={tickerTask && tid ? withFailure(notes[tid] ?? EMPTY_LINES, tickerTask) : EMPTY_LINES}
              busy={!!task && busyTask === task.id}
              onAct={props.onTaskAction ? act : undefined}
              onCardChanged={props.onRefresh}
            />
          );
        })}
        {streaming && (
          <div className="msg assistant">
            <div className="bubble md">
              {/* 流式过程中用纯文本（保留换行），避免每个片段都重新解析 Markdown；结束后由消息列表完整渲染 */}
              <span className="stream-plain">{streaming.text}</span>
              <span className="cursor">▍</span>
            </div>
          </div>
        )}
        {sending && !streaming && (
          <div className="msg assistant">
            <Thinking />
          </div>
        )}
        <div ref={bottomRef} />
      </div>
      <div className="composer">
        {pickerOpen && (
          <ul className="mention-list" role="listbox" aria-label="可指名的助手">
            {options.map((a, i) => (
              <li
                key={a.id}
                role="option"
                aria-selected={i === pick}
                className={i === pick ? "mention-item active" : "mention-item"}
                data-agent-id={a.id}
                // mousedown 而不是 click：避免先让输入框失焦、列表消失
                onMouseDown={(e) => {
                  e.preventDefault();
                  insertMention(a.id);
                }}
              >
                <strong>{a.name}</strong> <span className="muted">@{a.id}</span>
                {a.description && <span className="muted"> · {a.description}</span>}
              </li>
            ))}
          </ul>
        )}
        {mentionFail && (
          <div className="mention-fail" role="alert">
            <span>{mentionFail.message}</span>
            <span className="mention-fail-list">
              {mentionFail.candidates.map((c) => {
                const id = candidateId(c);
                return (
                  <button
                    key={c}
                    type="button"
                    className="btn"
                    data-agent-id={id}
                    onClick={() => {
                      // 把输入框里开头那个写错的 @记号 换成选中的助手
                      const m = /^(\s*)@[^\s@]*/.exec(text);
                      insertMention(id, m ? { start: m[1].length, end: m[0].length } : { start: 0, end: 0 });
                    }}
                  >
                    {c}
                  </button>
                );
              })}
            </span>
          </div>
        )}
        <textarea
          ref={inputRef}
          value={text}
          aria-label="输入消息"
          placeholder="输入消息，Enter 发送，Shift+Enter 换行"
          onChange={(e) => {
            setText(e.target.value);
            setCaret(e.target.selectionStart);
            setPick(0);
            setPickClosed(false);
            setMentionFail(null);
          }}
          onSelect={(e) => setCaret(e.currentTarget.selectionStart)}
          onFocus={() => props.onComposerFocusChange?.(true)}
          onBlur={() => props.onComposerFocusChange?.(false)}
          onKeyDown={(e) => {
            // 选择器打开时：上下选、Enter / Tab 插入、Esc 收起（输入法组字时不拦截）
            if (pickerOpen && !e.nativeEvent.isComposing) {
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                setPick((p) => (p + (e.key === "ArrowDown" ? 1 : options.length - 1)) % options.length);
                return;
              }
              if (e.key === "Enter" || e.key === "Tab") {
                e.preventDefault();
                insertMention(options[Math.min(pick, options.length - 1)].id);
                return;
              }
              if (e.key === "Escape") {
                e.preventDefault();
                setPickClosed(true);
                return;
              }
            }
            // 输入法组字过程中按 Enter 不发送
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault();
              submit();
            }
          }}
          rows={3}
        />
        <button className="btn primary" onClick={submit} disabled={sending || !text.trim()}>
          发送
        </button>
      </div>
    </div>
  );
}

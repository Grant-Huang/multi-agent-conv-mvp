import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { api, type DesktopSnapshotCardDto } from "../api";
import { SMT03_TASK_ID, type DesktopCard } from "./mockData";
import { S1AskBar, type S1BgJob } from "./S1AskBar";
import { AssistantReadPanel, type TaskNotice } from "./AssistantReadPanel";

type Props = {
  onOpenTask: (taskId: string, source: string) => void;
  onOpenEvidence: (taskId: string) => void;
  assistantName?: string;
  /** UXFIX-N（INTENT-023）：注意力列表同步序号；变化时重读快照，“为你关注”实时更新 */
  attentionRevision?: number;
  s1BgJob?: S1BgJob | null;
  onS1Ask?: (text: string) => void;
  onS1Delegate?: (text: string) => void;
  onOpenBgTask?: (job: S1BgJob) => void;
  s1Reply?: string | null;
  /** 委派任务终结通知（并入「为你关注」，#596 U-09） */
  taskNotices?: TaskNotice[];
  onOpenNotice?: (taskId: string) => void;
  /** 每次递增一次：滚动到「为你关注」栏并聚焦其标题（助理名按钮直达，#596 D2） */
  focusWatchTick?: number;
  /** 已完成定位后回调（App 据此清零，避免之后再次进入首页时重复滚动） */
  onWatchFocused?: () => void;
  /** #802：每次递增一次，把焦点移到首页输入框（点助理名触发，与 focusWatchTick 同时递增） */
  focusAskTick?: number;
  onAskFocused?: () => void;
};

function toCard(d: DesktopSnapshotCardDto): DesktopCard {
  return {
    id: d.id,
    zone: d.zone as DesktopCard["zone"],
    title: d.title,
    subtitle: d.subtitle,
    entityId: d.entity_id,
    badge: d.badge,
    simulated: d.simulated,
  };
}

function Zone({
  title,
  empty,
  cards,
  onOpen,
  onEvidence,
  badge,
  children,
  focusTick = 0,
  onFocused,
  hasExtra = false,
  focusHeading = true,
}: {
  title: string;
  /** #596 U-21：这一栏没有卡片时显示的一句引导 */
  empty: string;
  cards: DesktopCard[];
  onOpen: (c: DesktopCard) => void;
  onEvidence: (taskId: string) => void;
  /** 栏标题上的角标（如未读数）；0/空不显示 */
  badge?: number;
  /** 卡片列表之后的附加内容（如并入的助理消息） */
  children?: ReactNode;
  /** 变化时滚动到本栏并聚焦标题 */
  focusTick?: number;
  onFocused?: () => void;
  /** 栏内已有附加内容（如并入的助理消息）时，不再显示“现在没有”的空状态引导 */
  hasExtra?: boolean;
  /** 定位时是否把焦点放到本栏标题；焦点已交给别处（如首页输入框，#802）时传 false，只滚动 */
  focusHeading?: boolean;
}) {
  const headRef = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (focusTick > 0) {
      headRef.current?.scrollIntoView({ block: "start" });
      if (focusHeading) headRef.current?.focus({ preventScroll: true });
      onFocused?.();
    }
  }, [focusTick, onFocused, focusHeading]);
  return (
    <section className="desktop-zone" aria-label={title}>
      <h2 className="desktop-zone-title" ref={headRef} tabIndex={-1}>
        {title}
        {!!badge && (
          <span className="count" data-testid="watch-unread-badge" aria-label={`${badge} 条未读`}>
            {badge}
          </span>
        )}
      </h2>
      {cards.length === 0 && !hasExtra && (
        <p className="muted desktop-zone-empty" data-testid="zone-empty">
          {empty}
        </p>
      )}
      <ul className="desktop-card-list">
        {cards.map((c) => (
          <li key={c.id}>
            <div className="desktop-card-wrap">
              <button
                type="button"
                className="desktop-card"
                data-testid={c.id}
                onClick={() => onOpen(c)}
              >
                <span className="desktop-card-title">{c.title}</span>
                <span className="desktop-card-sub">{c.subtitle}</span>
                <span className="desktop-card-id">{c.entityId}</span>
                {c.simulated && <span className="desktop-sim">模拟</span>}
              </button>
              {c.entityId === SMT03_TASK_ID && (
                <button
                  type="button"
                  className="btn small desktop-evidence-btn"
                  data-testid="home-view-evidence"
                  onClick={() => onEvidence(c.entityId)}
                >
                  查看证据
                </button>
              )}
            </div>
          </li>
        ))}
      </ul>
      {children}
    </section>
  );
}

/** 首页三区：卡片来自真实快照 `/api/desktop/v1/snapshot`（T-82）。
 *  加载失败显示明确不可用并允许重试，不静默回退静态卡（宪章原则 8）。 */
export function DesktopHome({
  onOpenTask,
  onOpenEvidence,
  assistantName,
  attentionRevision = 0,
  s1BgJob = null,
  onS1Ask,
  onS1Delegate,
  onOpenBgTask,
  s1Reply = null,
  taskNotices,
  onOpenNotice,
  focusWatchTick = 0,
  onWatchFocused,
  focusAskTick = 0,
  onAskFocused,
}: Props) {
  const [watchUnread, setWatchUnread] = useState(0);
  // 并入「为你关注」的助理消息/任务通知条数（有则不显示空状态引导）
  const [watchExtra, setWatchExtra] = useState(0);
  const [cards, setCards] = useState<DesktopCard[] | null>(null);
  const [failed, setFailed] = useState(false);

  const load = useCallback(() => {
    setFailed(false);
    api
      .desktopSnapshot()
      .then((r) => setCards(r.cards.map(toCard)))
      .catch(() => setFailed(true));
  }, []);

  useEffect(() => {
    load();
  }, [load]);

  // UXFIX-N：提醒浮层轮询/动作使序号变化时重读快照，新提醒实时进入“为你关注”
  useEffect(() => {
    if (attentionRevision > 0) load();
  }, [attentionRevision, load]);

  const open = (c: DesktopCard) => onOpenTask(c.entityId, "home-card");
  return (
    <div className="desktop-home" data-testid="desktop-home">
      <header className="desktop-home-header">
        <h1>我的 AI 桌面</h1>
        {assistantName && (
          <p className="desktop-assistant-name" data-testid="home-assistant-name">
            助理：{assistantName}
          </p>
        )}
      </header>
      {onS1Ask && onS1Delegate && onOpenBgTask && (
        <>
          <S1AskBar
            bgJob={s1BgJob}
            onAsk={onS1Ask}
            onDelegate={onS1Delegate}
            onOpenBgTask={onOpenBgTask}
            assistantName={assistantName}
            focusTick={focusAskTick}
            onFocused={onAskFocused}
          />
          {s1Reply && (
            <p className="s1-reply" data-testid="s1-reply" role="status">
              {s1Reply}
            </p>
          )}
        </>
      )}
      {/* CH-U7（#321）：S1 输入框固定在栏内可视位置，卡片内容区单独滚动，不把输入框滚走 */}
      <div className="desktop-home-scroll">
        {failed && (
          <p className="muted" data-testid="snapshot-unavailable" role="status">
            首页快照暂不可用。
            <button type="button" className="btn small" data-testid="snapshot-retry" onClick={load}>
              重试
            </button>
          </p>
        )}
        {!failed && cards === null && (
          <p className="muted" data-testid="snapshot-loading" role="status">
            首页加载中…
          </p>
        )}
        {cards !== null && (
          <div className="desktop-zones">
            <Zone title="我的工作" empty="需要你亲自处理的事会放在这里，现在没有。" cards={cards.filter((c) => c.zone === "mine")} onOpen={open} onEvidence={onOpenEvidence} />
            <Zone title="交给助理的工作" empty="你交给助理去做的事会显示在这里，现在没有。" cards={cards.filter((c) => c.zone === "agent")} onOpen={open} onEvidence={onOpenEvidence} />
            {/* #596 U-09：助理消息（建议关注/紧急提醒/今日摘要/任务完成通知）与「为你关注」同一类，并成一栏 */}
            <Zone
              title="为你关注"
              empty="助理觉得值得你留意的提醒会出现在这里，现在没有。"
              cards={cards.filter((c) => c.zone === "watch")}
              onOpen={open}
              onEvidence={onOpenEvidence}
              badge={watchUnread}
              focusTick={focusWatchTick}
              onFocused={onWatchFocused}
              focusHeading={false}
              hasExtra={watchExtra > 0}
            >
              <AssistantReadPanel
                taskNotices={taskNotices}
                onOpenNotice={onOpenNotice}
                onUnreadChange={setWatchUnread}
                onCountChange={setWatchExtra}
              />
            </Zone>
          </div>
        )}
      </div>
    </div>
  );
}

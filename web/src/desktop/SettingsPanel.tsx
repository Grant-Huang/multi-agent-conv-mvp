import { useEffect, useRef, useState } from "react";
import { ConnectionDetails } from "../components/ConnectionDetails";
import type { Health } from "../api";
import { AgentsPanel } from "../components/AgentsPanel";
import { DiscoveryCard } from "../components/AgentCards";
import type { CatalogItem } from "../bindings/CatalogItem";
import { api } from "../api";
import { readAgentsIntroSeen, writeAgentsIntroSeen } from "./agentIntro";
import {
  SETTINGS_CATEGORIES,
  bumpProfileVersionForConflict,
  confirmMemory,
  correctMemory,
  fetchMemoriesWithRevoked,
  fetchMemory,
  fetchProfile,
  saveProfile,
  withdrawMemory,
  restoreMemory,
  type AssistantProfile,
  type MemoryEntry,
  memoryKindText,
  type SettingsCategoryId,
} from "./profileStore";

export type SettingsLayer = "categories" | "assistant" | "memory";

type Props = {
  layer: SettingsLayer;
  categoryId: SettingsCategoryId | null;
  memoryId: string | null;
  search: string;
  onNavigate: (next: {
    layer: SettingsLayer;
    categoryId: SettingsCategoryId | null;
    memoryId: string | null;
    search?: string;
  }) => void;
  onClose: () => void;
  onProfileSaved: (profile: AssistantProfile) => void;
  /** UXFIX-O（INTENT-024）：经场景捷径直达分类时，“返回 / Escape”直接关闭设置回到来源 */
  closeToSource?: boolean;
  /** UXFIX-B（INTENT-003）：服务端告知的测试模式；仅在 true 时渲染“注入冲突（测试）” */
  testFixtures?: boolean;
  /** #596 U-12：连接详情放在「连接与能力」 */
  health?: Health | null;
  /** #596 U-05：开发者模式开关放在设置里，会话页不再常驻入口 */
  devMode?: boolean;
  onToggleDevMode?: () => void;
};

export function SettingsPanel({
  layer,
  categoryId,
  memoryId,
  search,
  onNavigate,
  onClose,
  onProfileSaved,
  closeToSource = false,
  testFixtures = false,
  health = null,
  devMode = false,
  onToggleDevMode,
}: Props) {
  const [profile, setProfile] = useState<AssistantProfile | null>(null);
  const [draft, setDraft] = useState<AssistantProfile | null>(null);
  const [baseVersion, setBaseVersion] = useState(1);
  const [storedVersion, setStoredVersion] = useState(1);
  const [error, setError] = useState<string | null>(null);
  const [savedFlash, setSavedFlash] = useState(false);
  const [loading, setLoading] = useState(false);
  // T-88：连接与能力分类 = 助手发现卡（首次）+ 助手管理列表
  const [connectCatalog, setConnectCatalog] = useState<CatalogItem[] | null>(null);
  const [connectCardDismissed, setConnectCardDismissed] = useState(() => readAgentsIntroSeen());

  useEffect(() => {
    if (layer !== "categories" || categoryId !== "connect" || connectCardDismissed || connectCatalog) return;
    api
      .agentCatalog()
      .then(setConnectCatalog)
      .catch(() => setConnectCardDismissed(true));
  }, [layer, categoryId, connectCardDismissed, connectCatalog]);
  const [injecting, setInjecting] = useState(false);
  const [saving, setSaving] = useState(false);
  const [memories, setMemories] = useState<(MemoryEntry & { revoked: boolean })[]>([]);
  const [memoryDetail, setMemoryDetail] = useState<MemoryEntry | null>(null);
  const [memoryReload, setMemoryReload] = useState(0);
  const [memoryUndo, setMemoryUndo] = useState<{ id: string; until: number } | null>(null);
  const [memoryError, setMemoryError] = useState<string | null>(null);
  const [memoryLoading, setMemoryLoading] = useState(false);
  const draftRef = useRef(draft);
  draftRef.current = draft;

  useEffect(() => {
    if (layer !== "assistant") return;
    // 已有编辑态时不重拉（从记忆返回不得覆盖未保存草稿）
    if (draftRef.current !== null) return;
    let cancelled = false;
    setLoading(true);
    void fetchProfile()
      .then((p) => {
        if (cancelled) return;
        setProfile(p);
        setDraft(p);
        setBaseVersion(p.version);
        setStoredVersion(p.version);
        setError(null);
      })
      .catch((e: Error) => {
        if (!cancelled) setError(e.message);
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [layer]);

  useEffect(() => {
    if (layer !== "memory") return;
    let cancelled = false;
    setMemoryLoading(true);
    setMemoryError(null);
    if (memoryId) {
      void fetchMemory(memoryId)
        .then((m) => {
          if (!cancelled) setMemoryDetail(m);
        })
        .catch((e: Error) => {
          if (!cancelled) {
            setMemoryDetail(null);
            setMemoryError(e.message);
          }
        })
        .finally(() => {
          if (!cancelled) setMemoryLoading(false);
        });
    } else {
      void fetchMemoriesWithRevoked()
        .then((items) => {
          if (!cancelled) {
            setMemories(items);
            setMemoryDetail(null);
          }
        })
        .catch((e: Error) => {
          if (!cancelled) setMemoryError(e.message);
        })
        .finally(() => {
          if (!cancelled) setMemoryLoading(false);
        });
    }
    return () => {
      cancelled = true;
    };
  }, [layer, memoryId, memoryReload]);

  useEffect(() => {
    if (!memoryUndo) return;
    const left = memoryUndo.until - Date.now();
    if (left <= 0) {
      setMemoryUndo(null);
      return;
    }
    const timer = window.setTimeout(() => setMemoryUndo(null), left);
    return () => window.clearTimeout(timer);
  }, [memoryUndo]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (layer === "memory") {
        if (memoryId) onNavigate({ layer: "memory", categoryId: "assistant", memoryId: null });
        else onNavigate({ layer: "assistant", categoryId: "assistant", memoryId: null });
      } else if (layer === "assistant") {
        // UXFIX-O：捷径直达时一次返回即回到原工作；从设置首页进入的仍回分类列表
        if (closeToSource) onClose();
        else onNavigate({ layer: "categories", categoryId: null, memoryId: null });
      }
      else onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [layer, memoryId, onClose, onNavigate]);

  // #596 U-19：未实现的分组（placeholder）整个隐藏，做好一个把它的 placeholder 去掉就放出一个
  const filtered = SETTINGS_CATEGORIES.filter((c) => !("placeholder" in c && c.placeholder === true)).filter(
    (c) => !search.trim() || c.title.includes(search.trim()) || c.id.includes(search.trim().toLowerCase()),
  );

  const save = () => {
    if (!draft || saving || injecting) return;
    setSaving(true);
    void saveProfile(draft, baseVersion)
      .then((result) => {
        if (!result.ok) {
          setError(result.reason);
          setProfile(result.current);
          setStoredVersion(result.current.version);
          // 冲突不覆盖用户正在编辑的草稿字段（DESIGN A05）
          return;
        }
        setProfile(result.profile);
        setDraft(result.profile);
        setBaseVersion(result.profile.version);
        setStoredVersion(result.profile.version);
        setError(null);
        setSavedFlash(true);
        onProfileSaved(result.profile);
        window.setTimeout(() => setSavedFlash(false), 1200);
      })
      .finally(() => setSaving(false));
  };

  return (
    <div className="desktop-panel settings-panel" data-testid="settings-panel" role="dialog" aria-label="设置与管理">
      <header className="desktop-panel-head">
        <button
          type="button"
          className="btn small"
          data-testid="settings-back"
          onClick={() => {
            if (layer === "memory") {
              if (memoryId) onNavigate({ layer: "memory", categoryId: "assistant", memoryId: null });
              else onNavigate({ layer: "assistant", categoryId: "assistant", memoryId: null });
            } else if (layer === "assistant") {
              if (closeToSource) onClose();
              else onNavigate({ layer: "categories", categoryId: null, memoryId: null });
            }
            else onClose();
          }}
        >
          {layer === "categories" ? "关闭设置" : "返回上层"}
        </button>
        <h2>设置与管理</h2>
      </header>

      {layer === "categories" && (
        <div data-testid="settings-categories">
          <label className="settings-search">
            搜索
            <input
              data-testid="settings-search"
              aria-label="设置搜索"
              value={search}
              onChange={(e) =>
                onNavigate({ layer: "categories", categoryId: null, memoryId: null, search: e.target.value })
              }
              placeholder="助理 / 免打扰 / 记忆…"
            />
          </label>
          {filtered.length === 0 ? (
            <p className="desktop-panel-empty" data-testid="settings-search-empty">
              无匹配项，保留查询「{search}」
            </p>
          ) : (
            <ul className="settings-cat-list">
              {filtered.map((c) => (
                <li key={c.id}>
                  <button
                    type="button"
                    className="settings-cat"
                    data-testid={`settings-cat-${c.id}`}
                    onClick={() =>
                      onNavigate({
                        layer: c.id === "assistant" ? "assistant" : "categories",
                        categoryId: c.id,
                        memoryId: null,
                      })
                    }
                  >
                    {c.title}
                  </button>
                </li>
              ))}
            </ul>
          )}
          {layer === "categories" && categoryId === "connect" && (
            <div data-testid="settings-connect">
              {!connectCardDismissed && connectCatalog && (
                <DiscoveryCard
                  catalog={connectCatalog}
                  onDismiss={() => {
                    writeAgentsIntroSeen();
                    setConnectCardDismissed(true);
                  }}
                  onManage={() => {
                    writeAgentsIntroSeen();
                    setConnectCardDismissed(true);
                  }}
                />
              )}
              <AgentsPanel />
              <ConnectionDetails health={health} devMode={devMode} />
              {onToggleDevMode && (
                <div className="settings-dev-mode">
                  <button
                    type="button"
                    className="dev-toggle"
                    data-testid="dev-mode-toggle"
                    aria-pressed={devMode}
                    onClick={onToggleDevMode}
                  >
                    开发者模式：{devMode ? "开" : "关"}
                  </button>
                  <p className="muted">打开后右栏出现内省、节点、诊断、路由日志页签，仅供排查问题使用。</p>
                </div>
              )}
            </div>
          )}
        </div>
      )}

      {layer === "assistant" && (
        <div data-testid="settings-assistant">
          <p className="settings-crumb" data-testid="settings-crumb">
            设置 → 我的 AI 助理
          </p>
          {loading || !draft || !profile ? (
            <p className="muted">加载配置…</p>
          ) : (
            <form
              className="settings-form"
              onSubmit={(e) => {
                e.preventDefault();
                save();
              }}
            >
              {(
                [
                  ["name", "名称"],
                  ["avatar", "头像"],
                  ["role", "工作定位"],
                  ["soul", "沟通方式"],
                  ["taste", "判断标准"],
                  ["memoryPrinciple", "记忆原则"],
                  ["proactivity", "主动性"],
                ] as const
              ).map(([key, label]) => (
                <label key={key} className="settings-field">
                  {label}
                  <input
                    data-testid={`profile-${key}`}
                    aria-label={label}
                    value={draft[key]}
                    onChange={(e) => setDraft({ ...draft, [key]: e.target.value })}
                  />
                </label>
              ))}
              <div className="settings-actions">
                <button
                  type="submit"
                  className="btn primary"
                  data-testid="profile-save"
                  disabled={saving || injecting || loading}
                >
                  保存
                </button>
                {testFixtures && (
                <button
                  type="button"
                  className="btn small"
                  data-testid="profile-inject-conflict"
                  disabled={injecting || saving}
                  onClick={() => {
                    setInjecting(true);
                    void bumpProfileVersionForConflict()
                      .then(async () => {
                        const p = await fetchProfile();
                        setStoredVersion(p.version);
                        setError(null);
                      })
                      .catch((e: Error) => setError(e.message))
                      .finally(() => setInjecting(false));
                  }}
                >
                  注入冲突（测试）
                </button>
                )}
                <button
                  type="button"
                  className="btn small"
                  data-testid="profile-open-memory"
                  onClick={() =>
                    onNavigate({ layer: "memory", categoryId: "assistant", memoryId: null })
                  }
                >
                  查看记忆
                </button>
              </div>
              {error && (
                <p className="evidence-error" data-testid="profile-save-error" role="alert">
                  {error}
                </p>
              )}
              {savedFlash && (
                <p className="settings-saved" data-testid="profile-saved" role="status">
                  已保存 · 版本 {profile.version}
                </p>
              )}
              <p className="muted" data-testid="profile-version">
                编辑基线版本 {baseVersion} · 当前存档版本 {storedVersion}
              </p>
            </form>
          )}
        </div>
      )}

      {layer === "memory" && (
        <div data-testid="settings-memory">
          <p className="settings-crumb" data-testid="memory-crumb">
            设置 → 我的 AI 助理 → 记忆
            {memoryId ? " → 详情" : ""}
          </p>
          {memoryLoading ? (
            <p className="muted">加载记忆…</p>
          ) : memoryError ? (
            <p className="evidence-error" role="alert" data-testid="memory-error">
              {memoryError}
            </p>
          ) : memoryId && memoryDetail ? (
            <MemoryDetail
              entry={memoryDetail}
              onSaved={(m) => setMemoryDetail(m)}
              onWithdrawn={() => {
                if (memoryId) setMemoryUndo({ id: memoryId, until: Date.now() + 10_000 });
                setMemoryReload((n) => n + 1);
                onNavigate({ layer: "memory", categoryId: "assistant", memoryId: null });
              }}
              onBack={() => onNavigate({ layer: "memory", categoryId: "assistant", memoryId: null })}
            />
          ) : (
            <MemoryList
              items={memories.filter((m) => !m.revoked)}
              revoked={memories.filter((m) => m.revoked)}
              undoId={memoryUndo?.id ?? null}
              onOpen={(id) => onNavigate({ layer: "memory", categoryId: "assistant", memoryId: id })}
              onBack={() => onNavigate({ layer: "assistant", categoryId: "assistant", memoryId: null })}
              onUndo={() => {
                if (!memoryUndo) return;
                const id = memoryUndo.id;
                void restoreMemory(id).then(() => {
                  setMemoryUndo(null);
                  setMemoryReload((n) => n + 1);
                });
              }}
              onDismissUndo={() => setMemoryUndo(null)}
              onWithdrawn={(id) => {
                setMemoryUndo({ id, until: Date.now() + 10_000 });
                setMemoryReload((n) => n + 1);
              }}
              onRestore={(id) => {
                void restoreMemory(id).then(() => {
                  setMemoryUndo((current) => (current?.id === id ? null : current));
                  setMemoryReload((n) => n + 1);
                });
              }}
            />
          )}
        </div>
      )}
    </div>
  );
}

function MemoryList({
  items,
  revoked,
  undoId,
  onOpen,
  onBack,
  onUndo,
  onDismissUndo,
  onWithdrawn,
  onRestore,
}: {
  items: MemoryEntry[];
  revoked: MemoryEntry[];
  undoId: string | null;
  onOpen: (id: string) => void;
  onBack: () => void;
  onUndo: () => void;
  onDismissUndo: () => void;
  onWithdrawn: (id: string) => void;
  onRestore: (id: string) => void;
}) {
  const [confirmId, setConfirmId] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  return (
    <div data-testid="memory-list">
      {items.length === 0 ? (
        <p className="desktop-panel-empty">暂无记忆条目</p>
      ) : (
        <ul className="settings-cat-list">
          {items.map((m) => (
            <li key={m.id}>
              <button
                type="button"
                className="settings-cat"
                data-testid={`memory-item-${m.id}`}
                onClick={() => onOpen(m.id)}
              >
                {m.title}
                <span className="muted">有效期 {m.expires}</span>
                {/* #347：待确认的候选在列表里就能看出来 */}
                {!m.confirmed && (
                  <span className="muted" data-testid={`memory-pending-${m.id}`}>
                    待确认
                  </span>
                )}
              </button>
              <button
                type="button"
                className="btn small"
                data-testid="memory-withdraw"
                onClick={() => setConfirmId(m.id)}
              >
                撤回此记忆
              </button>
            </li>
          ))}
        </ul>
      )}
      {confirmId && (
        <div data-testid="memory-withdraw-confirm" role="alert">
          <p className="bad-text">
            撤回后这条记忆将不再参与下一次回答（已撤回记录的保留规则见分层记忆规则）。
          </p>
          <div className="settings-actions">
            <button
              type="button"
              className="btn small"
              data-testid="memory-withdraw-confirm-yes"
              disabled={busy}
              onClick={() => {
                const id = confirmId;
                setBusy(true);
                setErr(null);
                void withdrawMemory(id)
                  .then(() => {
                    setConfirmId(null);
                    onWithdrawn(id);
                  })
                  .catch((e: Error) => setErr(e.message))
                  .finally(() => setBusy(false));
              }}
            >
              确认撤回
            </button>
            <button
              type="button"
              className="btn small"
              data-testid="memory-withdraw-cancel"
              onClick={() => setConfirmId(null)}
            >
              取消
            </button>
          </div>
        </div>
      )}
      {undoId && (
        <div data-testid="memory-withdrawn-undo" role="status">
          <p className="settings-saved">已撤回（下一次回答不再参考）。10 秒内可撤销恢复。</p>
          <div className="settings-actions">
            <button type="button" className="btn small" data-testid="memory-undo-withdraw" onClick={onUndo}>
              撤销撤回
            </button>
            <button
              type="button"
              className="btn small"
              data-testid="memory-back-after-withdraw"
              onClick={onDismissUndo}
            >
              返回列表
            </button>
          </div>
        </div>
      )}
      <h4>已撤回</h4>
      {revoked.length === 0 ? (
        <p className="muted">没有已撤回的记忆</p>
      ) : (
        <ul className="settings-cat-list" data-testid="memory-revoked-list">
          {revoked.map((m) => (
            <li key={m.id}>
              <span data-testid={`memory-revoked-item-${m.id}`}>{m.title}</span>
              <button
                type="button"
                className="btn small"
                data-testid={`memory-restore-${m.id}`}
                onClick={() => onRestore(m.id)}
              >
                恢复
              </button>
            </li>
          ))}
        </ul>
      )}
      {err && (
        <p className="evidence-error" role="alert">
          {err}
        </p>
      )}
      <button type="button" className="btn small" data-testid="memory-back" onClick={onBack}>
        返回助理分类
      </button>
    </div>
  );
}

function MemoryDetail({
  entry,
  onSaved,
  onWithdrawn,
  onBack,
}: {
  entry: MemoryEntry;
  onSaved: (m: MemoryEntry) => void;
  onWithdrawn: () => void;
  onBack: () => void;
}) {
  const [draftBody, setDraftBody] = useState(entry.body);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  // UXFIX-T（#353）：有效期编辑与撤回确认
  const [draftExpires, setDraftExpires] = useState(entry.expires);
  const [confirmWithdraw, setConfirmWithdraw] = useState(false);

  useEffect(() => {
    setDraftBody(entry.body);
    setDraftExpires(entry.expires);
    setConfirmWithdraw(false);
    setErr(null);
  }, [entry.id, entry.body, entry.expires]);

  useEffect(() => {
    setMsg(null);
  }, [entry.id]);

  return (
    <div data-testid="memory-detail">
      <h3>{entry.title}</h3>
      <dl className="evidence-dl">
        <dt>来源</dt>
        <dd data-testid="memory-source">{entry.source}</dd>
        <dt>类型</dt>
        <dd data-testid="memory-kind">{memoryKindText(entry.kind)}</dd>
        <dt>确认状态</dt>
        <dd data-testid="memory-confirm">{entry.confirmed ? "已确认" : "待确认"}</dd>
        <dt>有效期</dt>
        <dd data-testid="memory-expires">{entry.expires}</dd>
      </dl>
      {/* #347：待确认的候选可确认（接受）；编辑=下面的纠错，拒绝=撤回，暂缓=先不动 */}
      {!entry.confirmed && (
        <div className="settings-actions">
          <button
            type="button"
            className="btn primary"
            data-testid="memory-confirm-btn"
            disabled={busy}
            onClick={() => {
              setBusy(true);
              setErr(null);
              void confirmMemory(entry.id)
                .then((m) => {
                  onSaved(m);
                  setMsg("已确认");
                })
                .catch((e: Error) => setErr(e.message))
                .finally(() => setBusy(false));
            }}
          >
            确认记住
          </button>
        </div>
      )}
      {/* UXFIX-T：有效期可编辑（PATCH expires） */}
      <div className="settings-actions">
        <input
          data-testid="memory-expires-input"
          aria-label="有效期"
          value={draftExpires}
          onChange={(e) => setDraftExpires(e.target.value)}
        />
        <button
          type="button"
          className="btn small"
          data-testid="memory-expires-save"
          disabled={busy || !draftExpires.trim() || draftExpires === entry.expires}
          onClick={() => {
            setBusy(true);
            setErr(null);
            void correctMemory(entry.id, { expires: draftExpires })
              .then((m) => {
                onSaved(m);
                setMsg("有效期已更新");
              })
              .catch((e: Error) => setErr(e.message))
              .finally(() => setBusy(false));
          }}
        >
          保存有效期
        </button>
      </div>
      <label className="settings-field">
        正文（可纠错）
        <textarea
          data-testid="memory-body-input"
          aria-label="记忆正文"
          rows={3}
          value={draftBody}
          onChange={(e) => setDraftBody(e.target.value)}
        />
      </label>
      <p className="muted" data-testid="memory-body">
        当前存档：{entry.body}
      </p>
      <div className="settings-actions">
        <button
          type="button"
          className="btn primary"
          data-testid="memory-correct-save"
          disabled={busy}
          onClick={() => {
            setBusy(true);
            setErr(null);
            void correctMemory(entry.id, { body: draftBody })
              .then((m) => {
                onSaved(m);
                setMsg("已纠错保存");
              })
              .catch((e: Error) => setErr(e.message))
              .finally(() => setBusy(false));
          }}
        >
          保存纠错
        </button>
        <button
          type="button"
          className="btn small"
          data-testid="memory-withdraw"
          disabled={busy}
          onClick={() => {
            // UXFIX-T：撤回需确认（撤回后下一次回答不再参考）
            setConfirmWithdraw(true);
          }}
        >
          撤回此记忆
        </button>
        <button type="button" className="btn small" data-testid="memory-detail-back" onClick={onBack}>
          返回记忆列表
        </button>
      </div>
      {confirmWithdraw && (
        <div data-testid="memory-withdraw-confirm" role="alert">
          <p className="bad-text">
            撤回后这条记忆将不再参与下一次回答（已撤回记录的保留规则见分层记忆规则）。
          </p>
          <div className="settings-actions">
            <button
              type="button"
              className="btn small"
              data-testid="memory-withdraw-confirm-yes"
              disabled={busy}
              onClick={() => {
                setBusy(true);
                setErr(null);
                void withdrawMemory(entry.id)
                  .then(() => {
                    setConfirmWithdraw(false);
                    onWithdrawn();
                  })
                  .catch((e: Error) => setErr(e.message))
                  .finally(() => setBusy(false));
              }}
            >
              确认撤回
            </button>
            <button
              type="button"
              className="btn small"
              data-testid="memory-withdraw-cancel"
              onClick={() => setConfirmWithdraw(false)}
            >
              取消
            </button>
          </div>
        </div>
      )}
      {msg && (
        <p className="settings-saved" data-testid="memory-correct-saved" role="status">
          {msg}
        </p>
      )}
      {err && (
        <p className="evidence-error" data-testid="memory-write-error" role="alert">
          {err}
        </p>
      )}
    </div>
  );
}

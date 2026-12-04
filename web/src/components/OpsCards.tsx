// 运营频道里的卡片（docs/mom/OPS_DESK.md，决定 60）：引擎状态快照；批准只在 OpsCase 卡上。
// World Adapter M0-3：world_mock 投影卡含方案/执行/核验入口（DES-UI）。
// World Adapter M2-5：provenance=des 走 approve-execute / 查证结果 / execution-evidence。
// UXFIX-P（#341，INTENT-2026-026）：执行回执与核验证据从引擎读取（CH-P6），
// 分层显示 已提交 → 源系统已受理 → 已核验，标来源；未执行时显示“尚未执行”（CH-P8）。
import { useEffect, useState } from "react";
import { api } from "../api";
import { constraintText, opsStageText } from "../desktop/opsStageText";
import type { ChatCard } from "../bindings/ChatCard";

/** 引擎案例视图（GET /api/mom/desk/cases/{id} → human_view）中回执相关字段的窄化类型 */
type OpsActionView = {
  key: string;
  tool: string;
  state: string;
  accepted_at: number;
  complete_at: number;
  receipt: string;
  verification: string | null;
};
type OpsOutboxView = { key?: string; sent_at?: number; provenance?: string };
type OpsEvidenceView = { source?: string; provenance?: string };
type OpsCaseView = {
  actions?: Record<string, OpsActionView>;
  outbox?: OpsOutboxView[];
  evidence?: Record<string, OpsEvidenceView>;
  provenance?: string;
  constraints?: string[];
  proposal?: unknown;
};

const PROV_LABEL: Record<string, string> = {
  mock: "模拟",
  world_mock: "模拟",
  simulation: "仿真",
  des: "仿真",
};

type OpsCase = Extract<ChatCard, { type: "ops_case" }>;
type OpsSummary = Extract<ChatCard, { type: "ops_summary" }>;

type Panel = null | "plan" | "execution" | "verify";

function fieldFromSummary(summary: string | undefined, key: string): string | null {
  if (!summary) return null;
  const m = summary.match(new RegExp(`${key}=([^\\s·]+)`));
  return m?.[1] ?? null;
}

// #597 U-16：案例紧急程度不再显示 P0～P3 内部编号，改白话。
const LEVEL_LABEL: Record<string, string> = {
  P0: "紧急",
  P1: "重要",
  P2: "一般",
  P3: "低",
};

function levelLabel(level: string): string {
  return LEVEL_LABEL[level] ?? level;
}

export function OpsCaseCard({ card, onChanged }: { card: OpsCase; onChanged?: () => void }) {
  // UXFIX-Q（INTENT-029）：阶段用中文；批准后与摘要一致显示“已批准，待执行”
  const stage = opsStageText(card.stage, card.approver);
  // INTENT-027（#340）验收：受阻原因与批准过期提示必须在卡面可见。引擎在卡片摘要里
  // 推导这两类提示（ops_desk build_card：「已批准，待执行（执行受阻：…）」/「批准已过期，
  // 需重新批准」）；#406 摘要改版后整段不再展示，按标记提取回显，不整段重显原文。
  const blockedNote = card.summary?.match(/（执行受阻：[^）]*）/)?.[0] ?? "";
  const expiredNote = card.summary?.includes("批准已过期") ? "批准已过期，需重新批准" : "";
  // #597 U-16：约束直接显示在卡面（引擎摘要携带「约束：…」段，constraintText 转白话）；
  // 无约束时不再出现「约束见下方」这句空指。
  const cardConstraints =
    card.summary
      ?.match(/(?:；|，)约束：(.+)$/)?.[1]
      ?.split("、")
      .map((c) => constraintText(c))
      .filter(Boolean) ?? [];
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [localApprover, setLocalApprover] = useState<string | null>(null);
  const [localExecutionId, setLocalExecutionId] = useState<string | null>(null);
  const [localWorldId, setLocalWorldId] = useState<string | null>(null);
  const [panel, setPanel] = useState<Panel>(null);
  const [confirmedEvidence, setConfirmedEvidence] = useState<string | null>(null);
  // UXFIX-P：引擎案例视图（回执 / 证据 / 来源），null=加载中，"error"=读取失败
  const [caseView, setCaseView] = useState<OpsCaseView | null | "error">(null);
  const approver = localApprover ?? card.approver;
  const planRevision =
    card.plan_revision == null ? null : Number(card.plan_revision);
  const isWorldMock = card.provenance === "world_mock";
  const isDes = card.provenance === "des";
  // MOM 模拟卡（provenance=simulation）：批准即执行（决定 2026-11-26-ops-approve-auto-execute）。
  // 已批准未执行时按钮仍在：受阻未过期=重试执行；过期=重新批准。
  // 标签与可见性以卡片携带的引擎状态为准（localApprover 只用于点击后到卡片刷新前的即时反馈，
  // 方案刷新会清掉引擎侧批准，此时按钮必须回到「批准」）。
  const isMomSim = card.provenance === "simulation";
  const executionId =
    localExecutionId ?? fieldFromSummary(card.summary, "execution_id");
  const worldId = localWorldId ?? fieldFromSummary(card.summary, "world_id");
  const approvalExpired = card.summary?.includes("批准已过期") ?? false;
  const cardApprover = card.approver;
  const canApprove =
    card.stage === "WAITING_HUMAN" &&
    !!card.scope &&
    planRevision != null &&
    !Number.isNaN(planRevision) &&
    (isMomSim || !cardApprover);
  const approveLabel = !cardApprover
    ? `批准（方案修订 ${planRevision ?? "—"}）`
    : approvalExpired
      ? "重新批准"
      : "重试执行";
  const showReceipt =
    card.stage === "VERIFYING" ||
    card.stage === "CLOSED" ||
    (card.summary?.includes("回执") ?? false) ||
    panel === "execution";
  const showVerify =
    card.stage === "VERIFYING" ||
    card.stage === "CLOSED" ||
    panel === "verify";
  const showDesEvidence =
    isDes && !!executionId && (confirmedEvidence != null || card.stage === "VERIFYING" || card.stage === "CLOSED");

  // 引擎回执数据：非 DES 案例从 human_view 读取；阶段变化时重读（就地更新）
  useEffect(() => {
    if (isDes) return;
    let cancelled = false;
    api
      .opsDeskCase(card.case_id)
      .then((d) => {
        if (!cancelled) setCaseView(d as OpsCaseView);
      })
      .catch(() => {
        if (!cancelled) setCaseView("error");
      });
    return () => {
      cancelled = true;
    };
  }, [card.case_id, card.stage, isDes]);

  const provLabel = PROV_LABEL[caseView && caseView !== "error" ? (caseView.provenance ?? "") : ""] ?? PROV_LABEL[card.provenance] ?? "模拟";

  const approve = async () => {
    if (!card.scope || planRevision == null) return;
    setBusy(true);
    setError(null);
    try {
      if (isDes) {
        const r = await api.worldDes.approveExecute({
          case_id: card.case_id,
          plan_revision: planRevision,
        });
        setLocalApprover(r.approver);
        if (r.execution_id) setLocalExecutionId(r.execution_id);
        if (r.world_id) setLocalWorldId(r.world_id);
      } else if (isWorldMock) {
        const r = await api.worldMock.approveOps({
          case_id: card.case_id,
          plan_revision: planRevision,
        });
        setLocalApprover(r.approver);
      } else {
        const r = await api.opsApprove(card.case_id, {
          scope: card.scope,
          plan_revision: planRevision,
        });
        setLocalApprover(r.approver);
      }
      onChanged?.();
    } catch (e) {
      const msg = String(e);
      if (msg.includes("stale") || msg.includes("expired") || msg.includes("409") || msg.includes("HTTP 409")) {
        setError("方案已更新，请刷新");
      } else {
        setError(msg);
      }
    } finally {
      setBusy(false);
    }
  };

  const verifyResult = async () => {
    if (!isDes || !executionId || !worldId) {
      setError("缺少 world_id 或 execution_id");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const r = await api.worldDes.confirm({
        world_id: worldId,
        execution_id: executionId,
      });
      setConfirmedEvidence(r.execution_id || executionId);
      onChanged?.();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section
      className={`agent-card ops-card level-${card.level.toLowerCase()}`}
      role="region"
      aria-label={`运营案例 ${card.case_id}`}
      data-testid="ops-case-card"
    >
      <h3>
        <span className="badge">{levelLabel(card.level)}</span> {card.title} <span className="badge sim">模拟</span>
      </h3>
      <p>
        <span data-testid="ops-stage">案例 {card.case_id} · {stage}</span>
      </p>
      {/* UXFIX-Q（INTENT-028）：约束用中文，原文折叠；摘要只保留阶段前缀（原文随引擎读取刷新）。
          testid 用 ops-stage-note：#406 曾沿用 ops-summary 与汇总卡消息（ChatView 的 ops_summary
          类型消息）撞名，E2E-OPSNOISE 的 getByTestId('ops-summary') strict mode 命中 11 个元素。 */}
      <p className="hint" data-testid="ops-stage-note">
        {stage}
        {blockedNote}
        {expiredNote}
        {cardConstraints.length > 0 ? `；约束：${cardConstraints.join("、")}` : ""}
      </p>
      {panel === "plan" && (
        <div className="hint" data-testid="ops-constraints">
          <ul>
            {(caseView && caseView !== "error" && caseView.constraints
              ? caseView.constraints
              : []
            ).map((c) => (
              <li key={c}>{constraintText(c)}</li>
            ))}
          </ul>
          <details>
            <summary className="muted">约束原文（英文）</summary>
            <ul>
              {(caseView && caseView !== "error" && caseView.constraints ? caseView.constraints : []).map((c) => (
                <li key={c}>{c}</li>
              ))}
            </ul>
          </details>
        </div>
      )}
      {approver ? <p className="hint">批准人：{approver}</p> : null}
      <div className="ops-card-actions">
        <button type="button" className="btn small" onClick={() => setPanel(panel === "plan" ? null : "plan")}>
          查看方案
        </button>
        {canApprove && (
          <button type="button" className="btn small" disabled={busy} onClick={approve}>
            {approveLabel}
          </button>
        )}
        <button
          type="button"
          className="btn small"
          onClick={() => setPanel(panel === "execution" ? null : "execution")}
        >
          查看执行
        </button>
        {(approver || card.stage === "VERIFYING" || isWorldMock) && (
          <button
            type="button"
            className="btn small"
            onClick={() => setPanel(panel === "verify" ? null : "verify")}
          >
            查看核验证据
          </button>
        )}
        {isDes && executionId && (
          <button type="button" className="btn small" disabled={busy} onClick={verifyResult}>
            查证结果
          </button>
        )}
      </div>
      {panel === "plan" && (
        <div className="hint" data-testid="ops-plan-points">
          <p data-testid="plan-revision">
            方案修订 {planRevision ?? "—"} · 范围 {card.scope ?? "—"} · 引擎模拟
          </p>
          {(() => {
            const p = caseView && caseView !== "error" ? caseView.proposal : undefined;
            if (!p || typeof p !== "object") return <p className="muted">方案要点读取中或不可用。</p>;
            const row = (label: string, v: unknown) =>
              v == null || v === "" ? null : <li>{label}：{String(v)}</li>;
            const rec = p as Record<string, unknown>;
            const rejected = Array.isArray(rec.rejected_alternatives)
              ? (rec.rejected_alternatives as Array<{ name?: string; reason?: string }>)
              : [];
            return (
              <ul>
                {row("目标产量", rec.quantity)}
                {row("可用产能", rec.capacity)}
                {row("转产耗时（分钟）", rec.tool_transfer_minutes)}
                {row("检验完成", rec.inspection_finish)}
                {row("交期", rec.deadline)}
                {row("其他订单影响", rec.other_order_impact)}
                {Array.isArray(rec.exclude_assets) && rec.exclude_assets.length > 0 && (
                  <li>排除资产：{(rec.exclude_assets as string[]).join("、")}</li>
                )}
                {rejected.map((r, i) => (
                  <li key={i}>未采纳：{r.name}（{r.reason}）</li>
                ))}
                {Array.isArray(rec.limitations) && rec.limitations.length > 0 && (
                  <li>限制：{(rec.limitations as string[]).join("；")}</li>
                )}
              </ul>
            );
          })()}
        </div>
      )}
      {showReceipt && (
        <div className="hint" data-testid="execution-receipt">
          {isDes ? (
            <p>
              执行回执（仿真）：已提交 → 已受理（{executionId}）
              {confirmedEvidence ? ` → 已核验（${confirmedEvidence}）` : ""}
            </p>
          ) : caseView === null ? (
            <p>执行回执：读取中…</p>
          ) : caseView === "error" ? (
            <p className="bad-text">执行回执：暂不可获取（引擎无此案例记录或读取失败）。</p>
          ) : (caseView.actions == null || Object.keys(caseView.actions).length === 0) &&
            (caseView.outbox == null || caseView.outbox.length === 0) ? (
            <p>
              执行回执（{provLabel}）：尚未执行
            </p>
          ) : (
            <>
              <p>
                执行回执（{provLabel}，来自引擎）：
              </p>
              <ul>
                {(caseView.outbox ?? []).map((o, i) => (
                  <li key={`outbox-${i}`}>
                    已提交
                    {o.sent_at != null ? `（t=${o.sent_at}）` : ""}
                    {o.key ? ` · ${o.key}` : ""}
                  </li>
                ))}
                {Object.values(caseView.actions ?? {}).map((a) => (
                  <li key={`action-${a.key}`}>
                    {a.key} · {a.tool}：已提交 → 源系统已受理（回执 {a.receipt} · t={a.accepted_at}）
                    {a.verification != null ? ` → 已核验（t=${a.complete_at} · ${a.verification}）` : ""}
                    {a.state === "FAILED" ? " · 执行失败" : ""}
                    {a.state === "UNKNOWN" ? " · 受理状态未知（未收到回执）" : ""}
                  </li>
                ))}
              </ul>
            </>
          )}
        </div>
      )}
      {isDes && executionId && (
        <p className="hint" data-testid="execution-id">
          {executionId}
        </p>
      )}
      {showDesEvidence && (
        <p className="hint" data-testid="execution-evidence" data-provenance="des">
          {confirmedEvidence ?? executionId}
        </p>
      )}
      {showVerify && (
        <div className="hint" data-testid="verify-evidence">
          {isDes ? (
            <p>核验证据（仿真）：{confirmedEvidence ?? executionId ?? "暂无核验证据"}</p>
          ) : caseView === null ? (
            <p>核验证据：读取中…</p>
          ) : caseView === "error" ? (
            <p className="bad-text">核验证据：暂不可获取（引擎无此案例记录或读取失败）。</p>
          ) : caseView.evidence && Object.keys(caseView.evidence).length > 0 ? (
            <>
              <p>核验证据（来自引擎）：</p>
              <ul>
                {Object.entries(caseView.evidence).map(([k, v]) => (
                  <li key={k}>
                    {k} · {v.source ?? "来源未知"}
                    {v.provenance ? `（${PROV_LABEL[v.provenance] ?? v.provenance}）` : ""}
                  </li>
                ))}
              </ul>
            </>
          ) : (
            <p>核验证据（{provLabel}）：暂无核验证据（未执行或未核验）。</p>
          )}
        </div>
      )}
      {error && (
        <p className="hint" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}

export function OpsSummaryCard({ card }: { card: OpsSummary }) {
  return (
    <section className="agent-card ops-card" role="region" aria-label="运营案例汇总">
      <h3>
        另有 {card.count} 条案例未单独发卡 <span className="badge sim">模拟</span>
      </h3>
      <p className="hint">超过每小时上限，已合并；全部案例见运营桌面。</p>
      <p className="hint">{card.case_ids.join("、")}</p>
    </section>
  );
}

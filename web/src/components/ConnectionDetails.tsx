// 连接详情（#596 U-12）：原先折叠在左栏「连接详情」里的诊断行，现放进「设置 → 连接与能力」。
import type { Health } from "../api";
import { roleLabel } from "../labels";

const KIND_LABEL: Record<string, string> = { builtin: "内置", cli: "CLI", acp: "ACP", node: "节点" };

/** devMode=false（正式界面）只给白话：谁连着、能不能用；模型地址、结构化模式、接入方式（ACP 等）只在开发者模式显示（#596 验收条件 2） */
export function ConnectionDetails({ health, devMode = false }: { health: Health | null; devMode?: boolean }) {
  if (!health) return null;
  return (
    <section className="connection-details" data-testid="connection-details">
      <h4>连接详情</h4>
      {(health.backends ?? []).map((b) => (
        <div key={b.name}>
          <span className={`dot ${b.ok ? "ok" : "bad"}`} />
          {b.name} {b.ok ? "已连接" : "未连接"}
          {b.slots.some((s) => s.server_busy) ? ` · ${b.slots.filter((s) => s.server_busy).length} 个槽位生成中` : ""}
        </div>
      ))}
      {/* 每个 agent 一行：名称 + 角色 + 接入方式。绿=已连通可调用，灰=已配置未连通，红=不可用；灰红的原因在悬停提示里 */}
      {health.agents.map((a) => {
        const status = a.link?.status ?? (a.enabled ? "connected" : "unavailable");
        const dot = status === "connected" ? "ok" : status === "configured" ? "idle" : "bad";
        return (
          <div key={a.id} className="agent-row" title={a.link?.reason}>
            <span className={`dot ${dot}`} />
            {a.name}
            <span className="agent-meta">{roleLabel(a.role)}{devMode ? ` · ${KIND_LABEL[a.kind] ?? a.kind}` : ""}</span>
            {!a.enabled && a.disabled_reason && <div className="bad-text agent-reason">{a.disabled_reason}</div>}
          </div>
        );
      })}
      {devMode && (
        <div className="health-detail">
          {(health.backends ?? []).map((b) => (
            <div key={b.name}>
              {b.base_url} · {b.server_models.join(", ") || b.model}
              {b.error && <div className="bad-text">{b.error}</div>}
            </div>
          ))}
          <div>结构化：{health.llm.structured_mode}</div>
        </div>
      )}
    </section>
  );
}

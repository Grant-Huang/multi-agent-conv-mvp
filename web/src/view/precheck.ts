// 图表卡渲染前的预检（V14、REQ-14）：任何一项不满足都降级为“表格 + 一句提示”，不白屏。
// 实测（#689）：A2UI 渲染器遇到目录外的组件既不报错也不画，所以必须在喂给它之前自己核对。
import type { ViewCard } from "../bindings/ViewCard";

/** 前端认识的契约版本；卡片版本更高就降级（V14） */
export const SUPPORTED_SCHEMA_VERSION = 1;
/** 前端认识的 A2UI 协议版本（卡里每条消息的 version 必须等于它） */
export const SUPPORTED_A2UI_VERSION = "1.0";
/** 组件目录 agentone/view/v1：与服务端 `view_card.rs` 的 CATALOG_COMPONENTS 同一份名单 */
export const CATALOG_ID = "agentone/view/v1";
export const CATALOG_COMPONENTS = ["Column", "Text", "Metric", "Table", "Chart"] as const;

export type PrecheckResult = { ok: true } | { ok: false; reason: string };

/** 返回 ok，或降级原因（给日志和测试看；界面只显示统一的一句提示） */
export function precheckView(view: ViewCard): PrecheckResult {
  const major = Number.parseInt(view.schema_version, 10);
  if (!Number.isFinite(major) || major > SUPPORTED_SCHEMA_VERSION) {
    return { ok: false, reason: `契约版本 ${view.schema_version} 高于前端支持的 ${SUPPORTED_SCHEMA_VERSION}` };
  }
  const a2ui = view.a2ui as Array<Record<string, any>> | undefined;
  if (!Array.isArray(a2ui) || a2ui.length === 0) return { ok: false, reason: "缺少编译好的 A2UI 消息" };
  for (const m of a2ui) {
    if (m?.version !== SUPPORTED_A2UI_VERSION) {
      return { ok: false, reason: `A2UI 协议版本 ${String(m?.version)} 不是 ${SUPPORTED_A2UI_VERSION}` };
    }
    const cs = m.createSurface?.catalogId;
    if (cs !== undefined && cs !== CATALOG_ID) return { ok: false, reason: `组件目录 ${String(cs)} 不认识` };
  }
  const unknown = a2ui
    .flatMap((m) => (m.updateComponents?.components as Array<{ component?: string }> | undefined) ?? [])
    .map((c) => c?.component)
    .filter((n) => !(CATALOG_COMPONENTS as readonly string[]).includes(String(n)));
  if (unknown.length > 0) return { ok: false, reason: `目录外的组件：${unknown.join("、")}` };
  return { ok: true };
}

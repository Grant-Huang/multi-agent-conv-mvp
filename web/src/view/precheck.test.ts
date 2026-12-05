// UT-VIEW-PRECHECK：图表卡渲染前预检（V14、REQ-14）。
import { describe, expect, it } from "vitest";
import type { ViewCard } from "../bindings/ViewCard";
import { precheckView } from "./precheck";

const good = (): ViewCard =>
  ({
    schema_version: "1",
    a2ui: [
      { version: "1.0", createSurface: { surfaceId: "s", catalogId: "agentone/view/v1" } },
      { version: "1.0", updateComponents: { surfaceId: "s", components: [{ id: "root", component: "Column", children: [] }, { id: "b", component: "Chart" }] } },
      { version: "1.0", updateDataModel: { surfaceId: "s", path: "/", value: {} } },
    ],
  }) as unknown as ViewCard;

describe("UT-VIEW-PRECHECK precheckView", () => {
  it("合格的卡通过", () => expect(precheckView(good())).toEqual({ ok: true }));
  it("契约版本更高 → 降级", () => {
    const v = good();
    v.schema_version = "2";
    expect(precheckView(v).ok).toBe(false);
  });
  it("契约版本不是数字 → 降级", () => {
    const v = good();
    v.schema_version = "x";
    expect(precheckView(v).ok).toBe(false);
  });
  it("缺少编译消息 → 降级", () => {
    const v = good();
    v.a2ui = [];
    expect(precheckView(v).ok).toBe(false);
  });
  it("A2UI 协议版本更高 → 降级", () => {
    const v = good();
    (v.a2ui[0] as any).version = "9.9";
    expect(precheckView(v).ok).toBe(false);
  });
  it("目录外的组件 → 降级并点名", () => {
    const v = good();
    (v.a2ui[1] as any).updateComponents.components.push({ id: "x", component: "HologramChart" });
    const r = precheckView(v);
    expect(r.ok).toBe(false);
    expect(!r.ok && r.reason).toContain("HologramChart");
  });
  it("可交互组件（Button）不在目录 → 降级", () => {
    const v = good();
    (v.a2ui[1] as any).updateComponents.components.push({ id: "b2", component: "Button" });
    expect(precheckView(v).ok).toBe(false);
  });
  it("目录名不对 → 降级", () => {
    const v = good();
    (v.a2ui[0] as any).createSurface.catalogId = "other/v1";
    expect(precheckView(v).ok).toBe(false);
  });
});

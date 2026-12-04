// 连接状态圆点：绿 = 已连通，灰 = 已配置但未连通，红 = 不可用；灰、红的原因写在悬停提示里
// #596 U-12：诊断行从左栏移到「设置 → 连接与能力」的 ConnectionDetails，断言本体不变
import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { Health } from "./api";
import { HealthBox } from "./App";
import { ConnectionDetails } from "./components/ConnectionDetails";

type Link = { status: "connected" | "configured" | "unavailable"; reason: string };

function agent(id: string, link: Link) {
  return {
    id,
    kind: "acp",
    agent_type: id,
    location: "本机",
    max_concurrent: 1,
    role: "coding",
    name: id,
    description: "",
    tools: [],
    enabled: link.status !== "unavailable",
    disabled_reason: link.status === "unavailable" ? link.reason : null,
    link,
  };
}

const health = {
  llm: { ok: true, base_url: "", model: "", server_models: [], error: null, structured_mode: "json_schema" },
  backends: [],
  agents: [
    agent("green-agent", { status: "connected", reason: "已连通" }),
    agent("grey-agent", { status: "configured", reason: "未连通：握手超时" }),
    agent("red-agent", { status: "unavailable", reason: "找不到命令 `x`" }),
  ],
} as unknown as Health;

function rowOf(container: HTMLElement, name: string): HTMLElement {
  const row = [...container.querySelectorAll<HTMLElement>(".agent-row")].find((r) => r.textContent?.includes(name));
  if (!row) throw new Error(`没有找到 ${name} 的行`);
  return row;
}

describe("agent 连接状态圆点", () => {
  it("绿灯=已连通，灰灯=已配置未连通，红灯=不可用", () => {
    const view = render(<ConnectionDetails health={health} />);
    expect(rowOf(view.container, "green-agent").querySelector(".dot")!.className).toContain("ok");
    expect(rowOf(view.container, "grey-agent").querySelector(".dot")!.className).toContain("idle");
    expect(rowOf(view.container, "red-agent").querySelector(".dot")!.className).toContain("bad");
  });

  it("灰灯和红灯的原因写在悬停提示里", () => {
    const view = render(<ConnectionDetails health={health} />);
    expect(rowOf(view.container, "grey-agent").title).toBe("未连通：握手超时");
    expect(rowOf(view.container, "red-agent").title).toBe("找不到命令 `x`");
  });
});

// #596 U-12：左栏只留一句白话状态，模型地址、结构化模式、agent 明细都不出现，也没有展开按钮
describe("左栏连接状态只留一句白话", () => {
  const withDetail = {
    ...health,
    llm: { ...health.llm, structured_mode: "json_schema" },
    backends: [{ name: "本机模型", ok: true, base_url: "http://127.0.0.1:1234", model: "qwen", server_models: ["qwen"], slots: [], error: null }],
  } as unknown as Health;

  it("没有「连接详情」按钮，也看不到 json_schema / 模型地址 / agent 名", () => {
    const view = render(<HealthBox health={withDetail} />);
    expect(view.getByText(/连接正常/)).toBeTruthy();
    expect(view.queryByRole("button", { name: /连接详情/ })).toBeNull();
    const text = view.container.textContent ?? "";
    for (const leaked of ["json_schema", "结构化", "127.0.0.1", "green-agent", "ACP"]) expect(text).not.toContain(leaked);
  });
});

// #673 验收 3：正式界面不显示接入方式（ACP 等）；开发者模式仍要显示，不能一起藏掉。
import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { Health } from "./api";
import { ConnectionDetails } from "./components/ConnectionDetails";

const health = {
  llm: { ok: true, base_url: "", model: "", server_models: [], error: null, structured_mode: "json_schema" },
  backends: [],
  agents: [
    {
      id: "codex-acp",
      kind: "acp",
      agent_type: "codex-acp",
      location: "本机",
      max_concurrent: 1,
      role: "coding",
      name: "Codex",
      description: "",
      tools: [],
      enabled: true,
      disabled_reason: null,
      link: { status: "connected", reason: "已连通" },
    },
  ],
} as unknown as Health;

describe("连接详情里的接入方式", () => {
  it("正式界面：只有名称和角色，不出现 ACP", () => {
    const view = render(<ConnectionDetails health={health} />);
    expect(view.container.textContent).toContain("Codex");
    expect(view.container.textContent).not.toMatch(/\bACP\b/);
  });

  it("开发者模式：仍显示接入方式 ACP", () => {
    const view = render(<ConnectionDetails health={health} devMode />);
    expect(view.container.textContent).toMatch(/\bACP\b/);
  });
});

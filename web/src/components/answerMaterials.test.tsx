// #347 / #534：「本次参考了」——按层显示白话名称；撤回 / 过期 / 不存在 / 待核实各有徽标；
// 空列表、404、失败都给明确说明，不显示成“有来源”。
import { cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { AnswerMaterials } from "./AnswerMaterials";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const stub = (status: number, body: unknown) =>
  vi.stubGlobal("fetch", vi.fn(async () => ({ ok: status < 400, status, json: async () => body })));

const item = (layer: string, title: string, status = "", unverified = false) => ({
  layer, source_id: `${layer}-${title}`, title, at: "2026-12-01T08:00:00Z", unverified, status,
});

describe("AnswerMaterials", () => {
  it("列出各层来源，撤回 / 过期 / 待核实有徽标，正常记忆没有徽标", async () => {
    stub(200, {
      answer_message_id: "m1", conversation_id: "c1",
      materials: [item("L3", "喜欢简短回答", "active"), item("L3", "旧偏好", "revoked"), item("L3", "临时约定", "expired"), item("L5", "夜班异常", "", true), item("L2", "上周的对话")],
    });
    const view = render(<AnswerMaterials messageId="m1" />);
    fireEvent.click(view.getByTestId("msg-materials-toggle"));
    await waitFor(() => expect(view.getAllByTestId("material-item")).toHaveLength(5));
    const rows = view.getAllByTestId("material-item").map((r) => r.textContent ?? "");
    expect(rows[0]).toContain("记忆");
    expect(rows[0]).not.toMatch(/已撤回|已过期|待核实/);
    expect(rows[1]).toContain("已撤回");
    expect(rows[2]).toContain("已过期");
    expect(rows[3]).toContain("发现");
    expect(rows[3]).toContain("待核实");
    expect(rows[4]).toContain("历史消息");
    expect(rows[4]).toContain("2026-12-01");
    expect(view.container.textContent).not.toContain("L3"); // 不暴露内部层编号
  });

  it("空列表明确说没有用到", async () => {
    stub(200, { answer_message_id: "m1", conversation_id: "c1", materials: [] });
    const view = render(<AnswerMaterials messageId="m1" />);
    fireEvent.click(view.getByTestId("msg-materials-toggle"));
    await waitFor(() => view.getByText("这次回答没有用到记忆或历史资料。"));
    expect(view.queryAllByTestId("material-item")).toHaveLength(0);
  });

  it("404 说没有记录来源，其它失败报错（不静默）", async () => {
    stub(404, { message: "not found" });
    const a = render(<AnswerMaterials messageId="m1" />);
    fireEvent.click(a.getByTestId("msg-materials-toggle"));
    await waitFor(() => a.getByText("这条回答没有记录参考来源。"));
    cleanup();

    stub(500, { message: "boom" });
    const b = render(<AnswerMaterials messageId="m1" />);
    fireEvent.click(b.getByTestId("msg-materials-toggle"));
    await waitFor(() => expect(b.getByRole("alert").textContent).toContain("boom"));
  });
});

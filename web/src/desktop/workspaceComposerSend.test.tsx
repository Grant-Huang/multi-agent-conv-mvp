// #596 U-04：真实任务的工作区输入必须真发送；失败时如实报错并保留草稿，不得装作「已受理」。
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { WorkspaceComposer } from "./WorkspaceComposer";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  localStorage.clear();
  sessionStorage.clear();
});

/** 按 URL 路由的 fetch stub：草稿同步类请求一律失败（组件按本地草稿工作），消息接口按 sendOk 决定 */
function stubFetch(sendOk: boolean) {
  const calls: string[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init?: { method?: string; body?: string }) => {
      calls.push(`${init?.method ?? "GET"} ${url}`);
      if (url.includes("/messages") && init?.method === "POST") {
        if (!sendOk) return { ok: false, status: 500, json: async () => ({ message: "模型服务不可用" }), text: async () => "模型服务不可用" };
        return { ok: true, status: 200, json: async () => ({ reply: { content: "好的，已记录" }, task: null }), text: async () => "" };
      }
      return { ok: false, status: 404, json: async () => ({}), text: async () => "" };
    }),
  );
  return calls;
}

describe("WorkspaceComposer 真实任务发送", () => {
  it("发送失败：显示失败原因、保留草稿，不出现「已受理」", async () => {
    stubFetch(false);
    render(<WorkspaceComposer taskId="T-real" conversationId="conv-1" />);
    const box = screen.getByRole("textbox", { name: "工作区输入" }) as HTMLTextAreaElement;
    fireEvent.change(box, { target: { value: "补充一点" } });
    fireEvent.click(screen.getByTestId("workspace-send"));
    await waitFor(() => expect(screen.getByTestId("workspace-reply").textContent).toContain("发送失败"));
    expect(screen.getByTestId("workspace-reply").textContent).not.toContain("已受理");
    expect(box.value).toBe("补充一点");
  });

  it("任务所在会话还没读到（null）：不能发送", () => {
    stubFetch(true);
    render(<WorkspaceComposer taskId="T-real" conversationId={null} />);
    fireEvent.change(screen.getByRole("textbox", { name: "工作区输入" }), { target: { value: "补充一点" } });
    expect((screen.getByTestId("workspace-send") as HTMLButtonElement).disabled).toBe(true);
  });

  it("发送成功：回执不带「模拟」，草稿清空", async () => {
    stubFetch(true);
    render(<WorkspaceComposer taskId="T-real" conversationId="conv-1" />);
    // 等组件挂载时的远端草稿读取（失败回落本地）先落定，避免它晚于输入覆盖文本
    await new Promise((r) => setTimeout(r, 100));
    const box = screen.getByRole("textbox", { name: "工作区输入" }) as HTMLTextAreaElement;
    fireEvent.change(box, { target: { value: "补充一点" } });
    fireEvent.click(screen.getByTestId("workspace-send"));
    await waitFor(() => expect(screen.getByTestId("workspace-reply").textContent).toContain("已发送"));
    expect(screen.getByTestId("workspace-reply").textContent).not.toContain("模拟");
    await waitFor(() => expect(box.value).toBe(""));
  });
});

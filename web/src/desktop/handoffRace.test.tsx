// #605：用户在「桌面草稿」输入时，先发出的刷新响应晚到，不得用服务端旧值覆盖本地输入
// （E2E-ADD01-02 红灯的真实原因：poll 里最后一次点「刷新」的响应落在 fill 之后）。
import { cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { HandoffMockPanel } from "./HandoffMockPanel";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const handoff = (desktopText: string) => ({
  task_id: "T1", conversation_id: "C1", run_id: "R1", read_message_id: "M1",
  phone_text: "", phone_version: 1, desktop_text: desktopText, desktop_version: 1,
  conflict: false, chosen: null, voice_shared: false,
});
const ok = (body: unknown) => ({ ok: true, status: 200, json: async () => body, text: async () => JSON.stringify(body) });

describe("跨端续接：晚到的刷新响应不覆盖用户输入", () => {
  it("刷新响应在输入之后才返回时，输入框仍是用户输入的文字", async () => {
    let releaseRefresh: (() => void) | null = null;
    let handoffGets = 0;
    vi.stubGlobal("fetch", vi.fn(async (url: string, init?: { method?: string; body?: string }) => {
      if (url.endsWith("/handoff/draft")) return ok({ handoff: handoff(JSON.parse(init!.body!).text) });
      if (url.endsWith("/voice")) return ok({ session: {} });
      if (url.endsWith("/handoff")) {
        handoffGets += 1;
        if (handoffGets === 1) return ok({ handoff: handoff("") }); // 挂载时的首次读取：立即返回
        await new Promise<void>((r) => { releaseRefresh = r; });     // 点「刷新」发出的读取：先挂起
        return ok({ handoff: handoff("") });                         // 返回的是输入之前的旧状态
      }
      return ok({});
    }));

    const view = render(<HandoffMockPanel taskId="T1" />);
    await waitFor(() => view.getByTestId("handoff-desktop"));
    fireEvent.click(view.getByTestId("handoff-refresh")); // 刷新请求发出，响应未回
    await waitFor(() => expect(releaseRefresh).not.toBeNull());
    fireEvent.change(view.getByTestId("handoff-desktop"), { target: { value: "桌面续写草稿" } });
    releaseRefresh!(); // 旧响应此时才返回
    await new Promise((r) => setTimeout(r, 50));
    expect((view.getByTestId("handoff-desktop") as HTMLInputElement).value).toBe("桌面续写草稿");
  });
});

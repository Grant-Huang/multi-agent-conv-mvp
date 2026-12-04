// #577：助理消息（私聊）显示专业 Agent 署名、时间和关联任务；系统消息不显示“来自”。
import { cleanup, render, screen, waitFor, fireEvent } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { AssistantReadPanel } from "./AssistantReadPanel";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

type Item = {
  id: string;
  kind: string;
  title: string;
  body: string;
  read: boolean;
  source?: string;
  created_at?: string;
  task_id?: string | null;
};

/** 助理消息列表按参数返回 */
function stub(items: Item[]) {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => ({
      ok: true,
      status: 200,
      json: async () => ({ items, unread_count: items.filter((i) => !i.read).length }),
    })),
  );
}

describe("助理消息的署名、时间与关联任务", () => {
  it("专业 Agent 的消息显示署名、时间，并能打开关联任务", async () => {
    stub([
      {
        id: "m-q",
        kind: "ordinary",
        title: "建议复核首件检验",
        body: "正文",
        read: false,
        source: "质量 Agent",
        created_at: "2026-12-04T09:30:00+00:00",
        task_id: "TASK-9",
      },
    ]);
    const opened: string[] = [];
    render(<AssistantReadPanel onOpenNotice={(id) => opened.push(id)} />);
    const src = await screen.findByTestId("asst-read-source-m-q");
    expect(src.textContent).toContain("质量 Agent");
    expect(screen.getByTestId("asst-read-time-m-q").textContent?.trim()).not.toBe("");
    fireEvent.click(screen.getByTestId("asst-read-task-m-q"));
    expect(opened).toEqual(["TASK-9"]);
  });

  it("系统消息（无署名、无时间、无任务）不显示“来自”和任务入口", async () => {
    stub([{ id: "m-sys", kind: "ordinary", title: "系统提示", body: "正文", read: false, source: "", created_at: "", task_id: null }]);
    render(<AssistantReadPanel />);
    await waitFor(() => expect(screen.getByTestId("asst-read-item-m-sys")).toBeTruthy());
    expect(screen.queryByTestId("asst-read-source-m-sys")).toBeNull();
    expect(screen.queryByTestId("asst-read-time-m-sys")).toBeNull();
    expect(screen.queryByTestId("asst-read-task-m-sys")).toBeNull();
  });
});

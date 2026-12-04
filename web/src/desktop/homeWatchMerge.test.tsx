// #596 U-09 × U-21：「为你关注」栏并入助理消息后，栏里有助理消息时不得再写“现在没有”；
// 没有任何卡片也没有助理消息时才显示空状态引导。
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DesktopHome } from "./DesktopHome";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

/** 首页快照无任何卡片；助理消息列表按参数返回 */
function stub(items: Array<{ id: string; kind: string; title: string; body: string; read: boolean }>) {
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string) => {
      if (url.includes("/assistant/messages")) {
        return { ok: true, status: 200, json: async () => ({ items, unread_count: items.filter((i) => !i.read).length }) };
      }
      return { ok: true, status: 200, json: async () => ({ cards: [], test_fixtures: false }) };
    }),
  );
}

describe("首页「为你关注」栏的空状态与助理消息", () => {
  it("有助理消息时，该栏不显示“现在没有”，标题带未读角标", async () => {
    stub([{ id: "m1", kind: "ordinary", title: "建议关注", body: "正文", read: false }]);
    render(<DesktopHome onOpenTask={() => {}} onOpenEvidence={() => {}} />);
    const zone = await screen.findByRole("region", { name: "为你关注" });
    await waitFor(() => expect(screen.getByTestId("watch-unread-badge").textContent).toBe("1"));
    // 角标与“有额外内容”状态分两次回调更新，二者都稳定后再断言（避免 CI 上的时序抖动）
    await waitFor(() => expect(zone.querySelector('[data-testid="zone-empty"]')).toBeNull());
  });

  it("没有卡片也没有助理消息时，该栏显示空状态引导", async () => {
    stub([]);
    render(<DesktopHome onOpenTask={() => {}} onOpenEvidence={() => {}} />);
    const zone = await screen.findByRole("region", { name: "为你关注" });
    await waitFor(() => expect(zone.querySelector('[data-testid="zone-empty"]')).not.toBeNull());
  });
});

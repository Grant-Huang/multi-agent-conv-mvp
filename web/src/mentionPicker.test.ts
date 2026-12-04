// #577 M3：输入框 @ 记号的识别口径（与后端一致：@ 在开头或空白之后，token 到空白为止）。
import { describe, expect, it } from "vitest";
import { activeMention, candidateId } from "./components/ChatView";

describe("UT-MENTION-PARSE activeMention", () => {
  it("光标前是 @ 记号时返回位置与过滤词", () => {
    expect(activeMention("@", 1)).toEqual({ start: 0, query: "" });
    expect(activeMention("帮我 @gen", 7)).toEqual({ start: 3, query: "gen" });
    expect(activeMention("@通用 ", 4)).toBeNull(); // 记号后面已有空白：不再是正在输入的 @
  });
  it("邮箱、词中间的 @ 不算指名", () => {
    expect(activeMention("a@b.com", 7)).toBeNull();
    expect(activeMention("没有at", 4)).toBeNull();
  });
  it("只看光标之前的文字", () => {
    expect(activeMention("@gen 后面还有字", 4)).toEqual({ start: 0, query: "gen" });
  });
});

describe("UT-MENTION-PARSE candidateId", () => {
  it("从「id（名称）」取 id", () => {
    expect(candidateId("general（General Agent）")).toBe("general");
    expect(candidateId("hand")).toBe("hand");
  });
});

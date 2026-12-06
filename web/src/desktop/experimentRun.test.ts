// UT-EXPRUN（#755 S1-f ②）：实验运行视图的纯逻辑。
import { describe, expect, it } from "vitest";
import { EXP_RATIOS, normalizeTrend, ratioToWire, validateUntil } from "./experimentRun";

describe("UT-EXPRUN", () => {
  it("速度比六档，最后一档是“最快”，发给接口时是 max", () => {
    expect(EXP_RATIOS.map((r) => r.label)).toEqual(["1:1", "1:5", "1:15", "1:30", "1:60", "最快"]);
    expect(ratioToWire("max")).toBe("max");
    expect(ratioToWire(15)).toBe(15);
  });

  it("停止分钟：空表示不设；非法值给中文提示", () => {
    expect(validateUntil("", 30, 480)).toEqual({ ok: true, value: null });
    expect(validateUntil("120", 30, 480)).toEqual({ ok: true, value: 120 });
    for (const bad of ["abc", "12.5", "30", "10", "481", "-1"]) {
      const r = validateUntil(bad, 30, 480);
      expect(r.ok, bad).toBe(false);
      if (!r.ok) expect(r.message).toContain("分钟");
    }
  });

  it("趋势：只取有点的序列并按分钟排序；缺字段不崩", () => {
    expect(normalizeTrend(undefined)).toEqual([]);
    expect(normalizeTrend({ series: [{ key: "a", label: "甲", points: [] }] })).toEqual([]);
    const s = normalizeTrend({ series: [{ key: "wip", label: "在制", points: [[10, 5], [0, 3]] }] });
    expect(s).toEqual([{ key: "wip", label: "在制", points: [[0, 3], [10, 5]] }]);
    expect(normalizeTrend({ series: "bad" } as never)).toEqual([]);
  });
});

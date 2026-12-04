// #596 U-15：作用域控件收成「一个控件 + 一行状态」；不再有重复的“固定任务 TASK-…”行
import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { ScopeControls } from "./ScopeControls";

afterEach(cleanup);

const base = {
  continueTaskId: "TASK-9",
  defaultTaskId: "TASK-9",
  onScope: () => {},
  onConvertTask: () => {},
  onCorrectLink: () => {},
  canConvert: false,
  canCorrect: true,
};

describe("ScopeControls 一个控件一行状态", () => {
  it("继续任务时任务号只出现在一行状态里，没有第二行“固定任务”", () => {
    const view = render(<ScopeControls {...base} scope="continue" reason="继续当前任务：TASK-9" />);
    expect(view.container.querySelector('[data-testid="scope-task-id"]')).toBeNull();
    expect(view.container.textContent).not.toContain("固定任务");
    const hits = (view.container.textContent ?? "").match(/TASK-9/g) ?? [];
    expect(hits.length).toBe(1);
  });

  it("「纠正关联」与状态在同一行里，不再另起一排动作按钮", () => {
    const view = render(<ScopeControls {...base} scope="auto" reason="自动关联：按当前工作区任务" />);
    const status = view.container.querySelector('[data-testid="scope-status"]');
    expect(status).not.toBeNull();
    expect(status!.textContent).toContain("自动关联");
    expect(status!.textContent).toContain("纠正关联");
  });
});

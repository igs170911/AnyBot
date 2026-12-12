import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { GoalPlanBar } from "./GoalPlanBar";
import { PLAN_ABANDON, PLAN_APPROVE, PLAN_CHANGE_PREFIX } from "./goalPlan";

afterEach(cleanup);

describe("GoalPlanBar", () => {
  it("renders plan approval controls and sends approve/revise/abandon actions", () => {
    const onSend = vi.fn();
    const onRevise = vi.fn();
    const notes = [
      "- [ ] 計畫目標：官網改版",
      "- [ ] 驗收：首頁有新標題",
      "- [ ] 改首頁",
    ].join("\n");

    render(
      <GoalPlanBar
        workNotes={notes}
        running={false}
        onSend={onSend}
        onRevise={onRevise}
      />,
    );

    expect(screen.getByText("官網改版")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: /核准並開始執行/ }));
    expect(onSend).toHaveBeenCalledWith(PLAN_APPROVE);

    fireEvent.click(screen.getByRole("button", { name: /修改計畫/ }));
    expect(onRevise).toHaveBeenCalledWith(PLAN_CHANGE_PREFIX);

    fireEvent.click(screen.getByRole("button", { name: /放棄計畫/ }));
    expect(onSend).toHaveBeenCalledWith(PLAN_ABANDON);
  });

  it("renders goal progress and expands step checklist", () => {
    const notes = [
      "- [ ] 目標：修正登入頁",
      "- [x] 讀登入元件",
      "- [ ] 補錯誤提示",
    ].join("\n");

    render(
      <GoalPlanBar
        workNotes={notes}
        running={true}
        onSend={() => {}}
        onRevise={() => {}}
      />,
    );

    expect(screen.getByText("修正登入頁")).toBeTruthy();
    expect(screen.getByText("1 / 2 步")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: /展開細節/ }));
    expect(screen.getByText("讀登入元件")).toBeTruthy();
    expect(screen.getByText("補錯誤提示")).toBeTruthy();
  });
});

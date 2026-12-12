import { describe, expect, it } from "vitest";
import { parseGoalPlan } from "./goalPlan";

describe("parseGoalPlan", () => {
  it("parses an unapproved plan with criteria, skip, and steps", () => {
    const notes = [
      "- [ ] 計畫目標：官網改版",
      "- [ ] 驗收：首頁顯示新標題",
      "不做：不改頁尾",
      "- [ ] 讀取首頁元件",
      "- [ ] 更新標題文案",
    ].join("\n");
    expect(parseGoalPlan(notes)).toEqual({
      kind: "plan",
      title: "官網改版",
      criteria: ["首頁顯示新標題"],
      skip: ["不改頁尾"],
      steps: [
        { text: "讀取首頁元件", done: false },
        { text: "更新標題文案", done: false },
      ],
    });
  });

  it("parses an active goal and tracks step progress", () => {
    const notes = [
      "- [ ] 目標：修正登入頁",
      "- [ ] 驗收：vitest 全過",
      "- [x] 找出登入元件",
      "- [ ] 補上錯誤提示",
    ].join("\n");
    expect(parseGoalPlan(notes)).toEqual({
      kind: "goal",
      title: "修正登入頁",
      done: false,
      verified: false,
      criteria: ["vitest 全過"],
      skip: [],
      steps: [
        { text: "找出登入元件", done: true },
        { text: "補上錯誤提示", done: false },
      ],
    });
  });

  it("detects a verified completed goal", () => {
    const notes = "- [x] 目標：簡介改好（已驗收）\n- [x] 改簡介";
    expect(parseGoalPlan(notes)).toEqual({
      kind: "goal",
      title: "簡介改好",
      done: true,
      verified: true,
      criteria: [],
      skip: [],
      steps: [{ text: "改簡介", done: true }],
    });
  });

  it("returns null for empty or plain notes without a goal", () => {
    expect(parseGoalPlan("")).toBeNull();
    expect(parseGoalPlan("- [ ] 一般備忘")).toBeNull();
  });
});

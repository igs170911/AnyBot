//! Unit tests for `turnParts`.
import { describe, expect, it } from "vitest";
import type { StepLine } from "../../lib/chatTypes";
import { LIVE_MAX, turnParts } from "./turnParts";

const step = (id: string, at?: number): StepLine => ({
  id,
  name: "read_file",
  args: {},
  state: "done",
  result: "",
  duration_ms: 1,
  seq: 1,
  ...(at === undefined ? {} : { at }),
});

describe("turnParts", () => {
  it("puts what was said before each call in the trail and keeps the rest as the answer", () => {
    const text = "我先讀人設。再寫進去。寫好了：\n\n- 一\n- 二";
    const p = turnParts({
      text,
      steps: [step("a", 6), step("b", 11)],
      original: undefined,
    });
    expect(p.trail.map((x) => (x.kind === "say" ? x.text : x.step.id))).toEqual(
      ["我先讀人設。", "a", "再寫進去。", "b"],
    );
    expect(p.answer).toBe("寫好了：\n\n- 一\n- 二");
    expect(p.said).toBe(2);
  });

  it("keeps all the text as the answer when there are no steps", () => {
    expect(turnParts({ text: "好", steps: [] }).answer).toBe("好");
  });

  it("keeps all the text as the answer when the rules rewrote it", () => {
    const p = turnParts({
      text: "改過的",
      steps: [step("a", 1)],
      original: "原",
    });
    expect(p.answer).toBe("改過的");
    expect(p.trail).toHaveLength(1);
  });

  it("keeps all the text as the answer when a step does not know where it was called", () => {
    const p = turnParts({ text: "說話", steps: [step("a")] });
    expect(p.answer).toBe("說話");
  });

  it("clamps places past the end of the text while the turn runs", () => {
    const p = turnParts({
      text: "短",
      steps: [step("a", 99)],
      status: "running",
    });
    expect(p.answer).toBe("");
    expect(p.trail[0]).toMatchObject({ kind: "say", text: "短" });
  });

  it("a finished turn with nothing after its last call answers with what it said", () => {
    const p = turnParts({
      text: "說到一半",
      steps: [step("a", 4)],
      status: "done",
    });
    expect(p.answer).toBe("說到一半");
    expect(p.trail).toHaveLength(1);
  });
});

// a line said on the way never shows as the answer first and then jumps into 「看過程」
describe("turnParts while the turn runs", () => {
  it("holds a short line back as live, not as the answer", () => {
    const p = turnParts({
      text: "讀好了。我再查一下",
      steps: [step("a", 4)],
      status: "running",
    });
    expect(p.answer).toBe("");
    expect(p.live).toBe("我再查一下");
  });

  it("holds a short first line back even before any step", () => {
    const p = turnParts({ text: "我先看一下", steps: [], status: "running" });
    expect(p.answer).toBe("");
    expect(p.live).toBe("我先看一下");
  });

  it("shows a long or multi-paragraph answer as it streams", () => {
    const long = "一".repeat(LIVE_MAX + 1);
    expect(turnParts({ text: long, steps: [], status: "running" }).answer).toBe(
      long,
    );
    const paras = "結果：\n\n- 一";
    const p = turnParts({ text: paras, steps: [], status: "running" });
    expect(p.answer).toBe(paras);
    expect(p.live).toBe("");
  });

  it("a finished turn with nothing after its last call answers with only its last line", () => {
    const p = turnParts({
      text: "我先讀。讀完了，都送出去了",
      steps: [step("a", 4), step("b", 13)],
      status: "done",
    });
    expect(p.answer).toBe("讀完了，都送出去了");
    expect(p.trail.map((x) => (x.kind === "say" ? x.text : x.step.id))).toEqual(
      ["我先讀。", "a", "b"],
    );
    expect(p.said).toBe(1);
  });

  it("never hides substantial multi-paragraph or fenced-code content when a trailing tool like remember runs", () => {
    const draft =
      "頁面先不動。這版給你改字：\n\n```\n老闆是我，上班的是 AI。\n```\n\n你直接改這三行回我。";
    const tail = "草稿在上面那三行。你改完貼回來就好。";
    const text = `${draft}${tail}`;
    const p = turnParts({
      text,
      steps: [step("mem", draft.length)],
      status: "done",
    });
    expect(p.answer).toContain("老闆是我，上班的是 AI。");
    expect(p.answer).toContain(tail);
    expect(p.said).toBe(0);
    expect(p.trail.map((x) => (x.kind === "say" ? x.text : x.step.id))).toEqual(
      ["mem"],
    );
  });
});

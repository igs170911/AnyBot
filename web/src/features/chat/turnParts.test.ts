//! Unit tests for `turnParts`.
import { describe, expect, it } from "vitest";
import type { StepLine } from "../../lib/chatTypes";
import { turnParts } from "./turnParts";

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

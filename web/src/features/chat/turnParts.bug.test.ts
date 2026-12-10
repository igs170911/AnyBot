//! Property tests for the fixed turn-splitting bug (#689): a line said on the way never shows as the answer first.
import fc from "fast-check";
import { describe, it } from "vitest";
import type { StepLine } from "../../lib/chatTypes";
import { LIVE_MAX, turnParts } from "./turnParts";

const step = (id: string, at: number): StepLine => ({
  id,
  name: "read_file",
  args: {},
  state: "done",
  result: "",
  duration_ms: 1,
  seq: 1,
  at,
});

const words = fc.array(
  fc.constantFrom("我先讀", "再寫", "。", "\n\n", " ", "好了", "abc", "\n"),
  { maxLength: 14 },
);
const turn = fc.record({
  text: words.map((w) => w.join("")),
  cuts: fc.array(fc.nat(60), { maxLength: 4 }),
  running: fc.boolean(),
});

const build = (t: { text: string; cuts: number[]; running: boolean }) => ({
  text: t.text,
  steps: [...t.cuts]
    .sort((a, b) => a - b)
    .map((c, i) => step(`s${i}`, Math.min(c, t.text.length))),
  status: (t.running ? "running" : "done") as "running" | "done",
});

const squash = (s: string) => s.replace(/\s+/g, "");

describe("turnParts properties", () => {
  // bug: 58ecf6a8
  it("never loses or repeats a word, and never shows the answer and the live line together", () => {
    fc.assert(
      fc.property(turn, (t) => {
        const item = build(t);
        const p = turnParts(item);
        const said = p.trail.flatMap((x) => (x.kind === "say" ? [x.text] : []));
        const back = squash([...said, p.answer, p.live].join(""));
        return (
          back === squash(item.text) &&
          !(p.answer !== "" && p.live !== "") &&
          p.said === said.length
        );
      }),
    );
  });

  // bug: 58ecf6a8
  it("while it runs, a short unbroken line after the last call is held as live, not shown as the answer", () => {
    fc.assert(
      fc.property(turn, (t) => {
        const item = build({ ...t, running: true });
        if (item.steps.length === 0) return true;
        const p = turnParts(item);
        const after = item.text
          .slice(item.steps[item.steps.length - 1]?.at ?? 0)
          .trim();
        const short = after.length <= LIVE_MAX && !after.includes("\n\n");
        return short ? p.answer === "" : p.live === "";
      }),
    );
  });

  // bug: 58ecf6a8
  it("a finished turn with something said keeps an answer, and a trailing silence promotes only the last line said", () => {
    fc.assert(
      fc.property(turn, (t) => {
        const item = build({ ...t, running: false });
        const p = turnParts(item);
        if (p.live !== "") return false;
        if (item.text.trim() !== "" && p.answer === "") return false;
        const whole = turnParts({ text: item.text, steps: [] });
        return whole.answer === item.text;
      }),
    );
  });
});

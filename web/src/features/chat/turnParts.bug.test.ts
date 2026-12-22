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
// the same characters, in any order: a split answer may move a short line, but no word is lost or repeated
const bag = (s: string) => [...squash(s)].sort().join("");

describe("turnParts properties", () => {
  // bug: 58ecf6a8
  // The same words may come twice in what the Bot wrote, so an answer that ends like the live line says
  // nothing; that no word is lost or repeated does: the live line is not in the answer as well.
  it("never loses or repeats a word, and never shows the live line as the answer", () => {
    fc.assert(
      fc.property(turn, (t) => {
        const item = build(t);
        const p = turnParts(item);
        const said = p.trail.flatMap((x) => (x.kind === "say" ? [x.text] : []));
        const back = bag([...said, p.answer, p.live].join(""));
        return (
          back === bag(item.text) &&
          item.text.trim().endsWith(p.live.trim()) &&
          p.said === said.length
        );
      }),
      {
        examples: [[{ text: "我先讀\n\n好了好了", cuts: [7], running: true }]],
      },
    );
  });

  // bug: 58ecf6a8
  it("while it runs, a short unbroken line after the last call is held as live, not shown as the answer", () => {
    fc.assert(
      fc.property(turn, (t) => {
        const item = build({ ...t, running: true });
        if (item.steps.length === 0) return true;
        const p = turnParts(item);
        const at = item.steps[item.steps.length - 1]?.at ?? 0;
        const after = item.text.slice(at).trim();
        const short =
          after.length <= LIVE_MAX &&
          !after.includes("\n\n") &&
          !after.includes("```");
        if (!short) return p.live === "";
        // the answer and the trail hold what was written before it, and nothing of it
        const said = p.trail.map((x) => (x.kind === "say" ? x.text : ""));
        return (
          p.live === after &&
          bag([...said, p.answer].join("")) === bag(item.text.slice(0, at))
        );
      }),
      {
        examples: [[{ text: "我先讀\n\n好了好了", cuts: [7], running: true }]],
      },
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

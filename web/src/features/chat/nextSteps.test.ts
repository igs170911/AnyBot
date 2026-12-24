import fc from "fast-check";
import { describe, expect, it } from "vitest";
import { splitNext } from "./nextSteps";
import { turnParts } from "./turnParts";

describe("splitNext", () => {
  it("takes_the_last_block_off_the_answer_and_reads_its_lines", () => {
    expect(
      splitNext(
        "做好了。\n\n```next\n- 改成表格\n2. 寄給陳小姐\n\n改成表格\n```\n",
      ),
    ).toEqual({ answer: "做好了。", next: ["改成表格", "寄給陳小姐"] });
  });

  it("offers_three_at_most_and_nothing_too_long_to_press", () => {
    const text = `好。\n\`\`\`next\n${"長".repeat(61)}\na\nb\nc\nd\n\`\`\``;
    expect(splitNext(text).next).toEqual(["a", "b", "c"]);
  });

  it("other_blocks_a_block_inside_a_block_and_an_answer_of_only_the_block_stay", () => {
    for (const text of [
      "```js\nnext\n```",
      "看：\n````md\n```next\na\n```\n````",
      "```next\na\n```",
      "先\n```next\na\n```\n後面還有字",
      "```nextjs\na\n```",
    ])
      expect(splitNext(text)).toEqual({ answer: text, next: [] });
  });

  it("while_it_arrives_the_block_never_shows_as_code", () => {
    const whole = "做好了。\n\n```next\n改成表格\n寄給陳小姐\n```";
    const from = whole.indexOf("next") + 4;
    for (let n = from; n <= whole.length; n++)
      expect(splitNext(whole.slice(0, n)).answer).toBe("做好了。");
  });

  it("an_answer_without_the_block_is_never_changed", () => {
    fc.assert(
      fc.property(fc.string(), (s) => {
        fc.pre(!s.includes("```next"));
        expect(splitNext(s)).toEqual({ answer: s, next: [] });
      }),
    );
  });

  it("a_finished_turn_gives_the_answer_and_what_is_next_apart", () => {
    const p = turnParts({
      text: "好了。\n\n```next\n再短一點\n```",
      steps: [],
      status: "done",
    } as unknown as Parameters<typeof turnParts>[0]);
    expect([p.answer, p.next]).toEqual(["好了。", ["再短一點"]]);
  });
});

import fc from "fast-check";
import { describe, expect, it } from "vitest";
import { fillIn, selectIn } from "./fillIn";

const words = fc
  .string()
  .filter((s) => !/[\u3010\u3011]/.test(s) && !/[:\uff1a]$/.test(s));

describe("fillIn", () => {
  it("selects_exactly_the_example_and_shows_no_marks", () => {
    fc.assert(
      fc.property(words, words, words, (a, example, b) => {
        const f = fillIn(`${a}\u3010${example}\u3011${b}`);
        expect(f.text).toBe(a + example + b);
        expect(f.label).toBe(f.text);
        expect(f.text.slice(f.select?.from, f.select?.to)).toBe(example);
      }),
    );
  });

  it("a_colon_waits_for_more_on_the_next_line", () => {
    const f = fillIn("幫我潤一下這段文字：");
    expect(f.label).toBe("幫我潤一下這段文字");
    expect(f.text).toBe("幫我潤一下這段文字：\n");
    expect(f.select).toEqual({ from: f.text.length, to: f.text.length });
  });

  it("anything_else_goes_out_as_it_is", () => {
    fc.assert(
      fc.property(words, (s) => {
        expect(fillIn(s)).toEqual({ label: s, text: s, select: null });
      }),
    );
  });

  it("puts_the_caret_there", () => {
    const box = document.createElement("textarea");
    document.body.append(box);
    box.value = "比較除濕機";
    selectIn(box, { from: 2, to: 5 });
    expect(document.activeElement).toBe(box);
    expect([box.selectionStart, box.selectionEnd]).toEqual([2, 5]);
    expect(() => selectIn(null, { from: 0, to: 0 })).not.toThrow();
    box.remove();
  });
});

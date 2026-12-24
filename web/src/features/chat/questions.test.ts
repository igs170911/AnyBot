import fc from "fast-check";
import { describe, expect, it } from "vitest";
import type { ChatItem } from "../../lib/api";
import { questionAbove, questionsOf } from "./questions";

const user = (seq: number, text: string, over = {}): ChatItem =>
  ({ kind: "user", seq, text, at_ms: 0, ...over }) as ChatItem;

describe("questionsOf", () => {
  it("names_each_message_in_one_line_without_what_it_quotes", () => {
    expect(
      questionsOf([
        user(1, "第一行\n第二行"),
        user(3, "> 舊的回答\n\n**這**是什麼"),
        user(5, "", { attachments: [{ id: 1, name: "帳單.pdf" }] }),
        user(7, ""),
        { kind: "notice", seq: 8, text: "x", at_ms: 0 } as ChatItem,
      ]),
    ).toEqual([
      { seq: 1, label: "第一行 第二行" },
      { seq: 3, label: "這是什麼" },
      { seq: 5, label: "帳單.pdf" },
    ]);
  });
});

describe("questionAbove", () => {
  it("is_the_last_one_out_of_view_and_never_covers_the_next", () => {
    fc.assert(
      fc.property(
        fc.array(fc.tuple(fc.nat(400), fc.integer({ min: 1, max: 200 })), {
          maxLength: 8,
        }),
        fc.integer({ min: 0, max: 3000 }),
        fc.integer({ min: 1, max: 80 }),
        (gaps, top, room) => {
          let y = 0;
          const rows = gaps.map(([gap, height], n) => {
            const at = y + gap;
            y = at + height;
            return { seq: n + 1, top: at, bottom: y };
          });
          const got = questionAbove(rows, top, room);
          const out = rows.filter((r) => r.bottom <= top);
          const next = rows[out.length];
          if (next && next.top < top + room) expect(got).toBeNull();
          else expect(got).toBe(out.at(-1)?.seq ?? null);
        },
      ),
    );
  });
});

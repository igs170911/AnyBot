import fc from "fast-check";
import { describe, expect, it } from "vitest";
import { followsAfter } from "./follow";

const px = fc.integer({ min: 0, max: 5000 });

describe("following the newest text", () => {
  it("goes_on_when_the_chat_got_shorter_and_the_browser_moved_the_view", () => {
    // measured in a browser: the dots left, the answer began
    expect(
      followsAfter(true, { top: 647, max: 647 }, { top: 625, max: 632 }),
    ).toBe(true);
    fc.assert(
      fc.property(px, fc.integer({ min: 1, max: 400 }), (max, less) => {
        const now = Math.max(0, max - less);
        expect(
          followsAfter(true, { top: max, max }, { top: now, max: now }),
        ).toBe(true);
      }),
    );
  });

  it("lets_go_as_soon_as_the_person_scrolls_up", () => {
    fc.assert(
      fc.property(
        px,
        fc.integer({ min: 2, max: 400 }),
        px,
        (top, up, grown) => {
          const was = { top: top + up, max: top + up };
          expect(followsAfter(true, was, { top, max: was.max + grown })).toBe(
            false,
          );
        },
      ),
    );
  });

  it("is_taken_back_only_at_the_bottom", () => {
    const was = { top: 100, max: 1000 };
    expect(followsAfter(false, was, { top: 900, max: 1000 })).toBe(false);
    expect(followsAfter(false, was, { top: 995, max: 1000 })).toBe(true);
  });
});

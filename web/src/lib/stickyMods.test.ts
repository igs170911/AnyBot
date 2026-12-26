import fc from "fast-check";
import { describe, expect, it } from "vitest";
import type { LiveInput } from "./liveInput";
import { type Mod, toggled, withMods } from "./stickyMods";

const mod = fc.constantFrom<Mod>("ctrl", "alt", "shift", "meta");

describe("Ctrl, Alt, Shift and Win pressed before a key", () => {
  // INV-live-11
  it("hold_exactly_what_was_pressed_an_odd_number_of_times_for_one_character", () => {
    fc.assert(
      fc.property(
        fc.array(mod),
        fc.stringMatching(/^[ -~]$/),
        (presses, text) => {
          const mods = presses.reduce<Mod[]>(toggled, []);
          const odd = (m: Mod) => presses.filter((p) => p === m).length % 2;
          expect([...mods].sort()).toEqual(
            [...new Set(presses)].filter(odd).sort(),
          );
          const out = withMods(mods, { type: "text", text });
          if (mods.length === 0) expect(out).toBeNull();
          else if (`${mods}` === "shift")
            expect(out).toEqual({ type: "text", text: text.toUpperCase() });
          else expect(out).toMatchObject({ type: "key", mods });
        },
      ),
    );
  });

  // INV-live-11
  it("never_change_words_or_the_mouse", () => {
    const point = { x: 1, y: 1, w: 2, h: 2 };
    const others: LiveInput[] = [
      { type: "text", text: "你" },
      { type: "text", text: "ab" },
      { type: "wheel", dx: 0, dy: 1, ...point },
      { type: "down", button: "left", count: 1, mods: [], ...point },
    ];
    for (const input of others) expect(withMods(["ctrl"], input)).toBeNull();
  });

  it("are_added_to_the_keys_that_are_not_characters", () => {
    expect(
      withMods(["alt"], { type: "key", key: "F4", mods: ["ctrl"], code: "F4" }),
    ).toEqual({ type: "key", key: "F4", mods: ["ctrl", "alt"] });
  });
});

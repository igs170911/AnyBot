import { describe, expect, it } from "vitest";
import { keyInput, modsOf, wheelPixels, wheelTurn } from "./liveInput";

const none = { ctrlKey: false, altKey: false, shiftKey: false, metaKey: false };

describe("what a key press is for a live view", () => {
  // FR-scr-15
  it("names_the_modifiers_held_in_a_fixed_order", () => {
    expect(modsOf(none)).toEqual([]);
    expect(
      modsOf({ ctrlKey: true, altKey: true, shiftKey: true, metaKey: true }),
    ).toEqual(["ctrl", "alt", "shift", "meta"]);
  });

  // FR-scr-15
  it("keeps_a_key_with_its_modifiers_and_drops_what_is_not_a_key_yet", () => {
    // a character with no shortcut key held is text (FR-br-14: typed quickly, it goes as one)
    expect(keyInput({ ...none, key: "a" })).toEqual({
      type: "text",
      text: "a",
    });
    expect(keyInput({ ...none, shiftKey: true, key: "A" })).toEqual({
      type: "text",
      text: "A",
    });
    expect(keyInput({ ...none, altKey: true, key: "a" })?.type).toBe("key");
    expect(keyInput({ ...none, key: "Enter" })?.type).toBe("key");
    expect(keyInput({ ...none, ctrlKey: true, key: "c" })).toEqual({
      type: "key",
      key: "c",
      mods: ["ctrl"],
    });
    expect(
      keyInput({ ...none, metaKey: true, shiftKey: true, key: "Tab" })?.type,
    ).toBe("key");
    for (const key of ["Shift", "Control", "Meta", "Process", "Dead"]) {
      expect(keyInput({ ...none, key })).toBeNull();
    }
    // AltGr on Windows
    expect(
      keyInput({
        ...none,
        ctrlKey: true,
        altKey: true,
        altGraph: true,
        key: "@",
      }),
    ).toEqual({ type: "text", text: "@" });
    // an input method has the key; the paste shortcut is the paste event's
    expect(keyInput({ ...none, key: "a", isComposing: true })).toBeNull();
    expect(keyInput({ ...none, ctrlKey: true, key: "v" })).toBeNull();
    expect(keyInput({ ...none, metaKey: true, key: "V" })).toBeNull();
  });
});

describe("a wheel turn", () => {
  // FR-br-14
  it("is_told_in_pixels_whether_the_mouse_counts_pixels_lines_or_pages", () => {
    expect(wheelPixels({ deltaX: 2, deltaY: -30, deltaMode: 0 }, 600)).toEqual({
      dx: 2,
      dy: -30,
    });
    expect(wheelPixels({ deltaX: 0, deltaY: 3, deltaMode: 1 }, 600)).toEqual({
      dx: 0,
      dy: 120,
    });
    expect(wheelPixels({ deltaX: 0, deltaY: 1, deltaMode: 2 }, 600)).toEqual({
      dx: 0,
      dy: 600,
    });
  });
});

describe("a wheel turn on a screen", () => {
  const turn = (deltaY: number, wheelDeltaY?: number, deltaMode = 0) => {
    const { dy, fine } = wheelTurn(
      { deltaX: 0, deltaY, wheelDeltaX: 0, wheelDeltaY, deltaMode },
      600,
    );
    return [dy, fine];
  };

  // FR-scr-15
  it("is_one_notch_for_one_notch_of_a_mouse_whatever_the_browser_makes_of_it", () => {
    // Chromium on Linux, on Windows, and with the page zoomed
    expect(turn(120, -120)).toEqual([100, false]);
    expect(turn(100, -120)).toEqual([100, false]);
    expect(turn(-66.7, 120)).toEqual([-100, false]);
    expect(turn(200, -240)).toEqual([200, false]);
    // Firefox: three lines, or the one line some mice are set to
    expect(turn(3, undefined, 1)).toEqual([100, false]);
    expect(turn(-6, undefined, 1)).toEqual([-200, false]);
    expect(turn(1, undefined, 1)).toEqual([100, false]);
  });

  // FR-scr-15
  it("is_in_pixels_for_a_touchpad_even_where_its_pixels_look_like_a_notch", () => {
    expect(turn(7, -7)).toEqual([7, true]);
    expect(turn(40, -120)).toEqual([40, true]);
    expect(turn(13)).toEqual([13, true]);
    expect(turn(1, undefined, 2)).toEqual([600, true]);
  });
});

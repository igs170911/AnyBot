import { describe, expect, it } from "vitest";
import { keyInput, modsOf } from "./liveInput";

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
    expect(keyInput({ ...none, key: "a" })).toEqual({
      type: "key",
      key: "a",
      mods: [],
    });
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
    // an input method has the key; the paste shortcut is the paste event's
    expect(keyInput({ ...none, key: "a", isComposing: true })).toBeNull();
    expect(keyInput({ ...none, ctrlKey: true, key: "v" })).toBeNull();
    expect(keyInput({ ...none, metaKey: true, key: "V" })).toBeNull();
  });
});

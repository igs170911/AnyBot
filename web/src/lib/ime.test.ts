import { describe, expect, it } from "vitest";
import { composing, isEnter } from "./ime";

describe("ime", () => {
  it("an Enter that confirms a word is not an Enter", () => {
    expect(isEnter({ key: "Enter", isComposing: true, keyCode: 229 })).toBe(
      false,
    );
  });
  it("Safari's confirming Enter (composition already ended, keyCode 229) is not an Enter", () => {
    expect(isEnter({ key: "Enter", isComposing: false, keyCode: 229 })).toBe(
      false,
    );
  });
  it("a plain Enter is an Enter", () => {
    expect(isEnter({ key: "Enter", isComposing: false, keyCode: 13 })).toBe(
      true,
    );
  });
  it("reads a React event's native event", () => {
    const native = { key: "Enter", isComposing: false, keyCode: 229 };
    expect(isEnter({ key: "Enter", nativeEvent: native })).toBe(false);
    expect(composing({ nativeEvent: native })).toBe(true);
  });
});

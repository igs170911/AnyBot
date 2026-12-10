//! Property tests for the fixed IME-Enter bug (#689).
import fc from "fast-check";
import { describe, it } from "vitest";
import { composing, isEnter } from "./ime";

const key = fc.constantFrom(
  "Enter",
  "a",
  "ArrowUp",
  "Escape",
  "Tab",
  " ",
  "Process",
);
const flag = fc.option(fc.boolean(), { nil: undefined });
const code = fc.option(fc.constantFrom(13, 229, 0, 65), { nil: undefined });

describe("ime properties", () => {
  // bug: 3d2b331e
  it("an Enter that confirms an input-method word is never an Enter for the page, in either event shape", () => {
    fc.assert(
      fc.property(key, flag, code, (k, isComposing, keyCode) => {
        const native = { key: k, isComposing, keyCode };
        const inIme = isComposing === true || keyCode === 229;
        return (
          composing(native) === inIme &&
          composing({ nativeEvent: native }) === inIme &&
          isEnter({ key: k, nativeEvent: native }) ===
            (k === "Enter" && !inIme) &&
          // Safari: the composition has ended (isComposing false) but keyCode 229 still marks the word
          isEnter({
            key: "Enter",
            nativeEvent: { key: "Enter", isComposing: false, keyCode: 229 },
          }) === false
        );
      }),
    );
  });
});

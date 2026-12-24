//! Property tests for the fixed IME-Enter bug (#689).
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import fc from "fast-check";
import { describe, expect, it } from "vitest";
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

  // Escape while a word is being chosen drops the word; it is not for the page either
  it("no source file reads Enter or Escape by itself: isEnter and isEscape know about input methods", () => {
    const own = [
      "src/lib/ime.ts",
      // gets `composing()` from its caller
      "src/features/chat/keys.ts",
      // stops every Enter on a button on purpose (FR-gate-13)
      "src/features/chat/approvalParts.tsx",
      // runs inside the widget's frame, on cells and choices nobody types in
      "src/ui/markdown/widget/kit/interactive.ts",
      "src/ui/markdown/widget/kit/parts.ts",
    ];
    const sources = (dir: string): string[] =>
      readdirSync(dir).flatMap((name) => {
        const path = join(dir, name);
        if (statSync(path).isDirectory()) return sources(path);
        return /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name)
          ? [path]
          : [];
      });
    const raw = /key\s*(===|!==)\s*"(Enter|Escape)"/;
    const bad = sources("src").filter(
      (f) => !own.includes(f) && raw.test(readFileSync(f, "utf8")),
    );
    expect(bad).toEqual([]);
  });
});

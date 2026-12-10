//! Property tests for the fixed send-key bugs (#689).
import fc from "fast-check";
import { describe, it } from "vitest";
import { keyAction, sendMode } from "./keys";

const press = fc.record({
  key: fc.constantFrom("Enter", "a", "Tab", "Escape", "ArrowUp"),
  shiftKey: fc.boolean(),
  metaKey: fc.boolean(),
  ctrlKey: fc.boolean(),
  isComposing: fc.boolean(),
});

describe("send key properties", () => {
  // bug: 116e179f
  it("while the Bot works the plain way interjects at once and the other way waits; idle both just send", () => {
    fc.assert(
      fc.property(
        fc.constantFrom<"send" | "alt">("send", "alt"),
        fc.boolean(),
        (act, running) => {
          const mode = sendMode(act, running);
          if (!running) return mode === "queue";
          return act === "send" ? mode === "now" : mode === "queue";
        },
      ),
    );
  });

  // bug: 116e179f
  it("only a plain Enter sends on a desktop, Ctrl or Cmd with Enter is the other way, and nothing else acts", () => {
    fc.assert(
      fc.property(press, fc.boolean(), (e, touch) => {
        const got = keyAction(e, touch);
        if (e.key !== "Enter" || e.isComposing) return got === "none";
        if (e.metaKey || e.ctrlKey) return got === "alt";
        return got === (touch || e.shiftKey ? "none" : "send");
      }),
    );
  });
});

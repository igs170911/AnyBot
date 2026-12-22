import { act, cleanup, renderHook } from "@testing-library/react";
import fc from "fast-check";
import { afterEach, describe, expect, it } from "vitest";
import { useEditable } from "./useEditable";

afterEach(cleanup);

describe("useEditable", () => {
  it("shows a value changed elsewhere while nothing was typed", () => {
    const h = renderHook((p: { saved: string }) => useEditable(p.saved), {
      initialProps: { saved: "a" },
    });
    h.rerender({ saved: "b" });
    expect(h.result.current.text).toBe("b");
  });

  it("an answer never replaces words typed after what it answers", () => {
    const word = fc.constantFrom("a", "b", "a ", "ab", "");
    const step = fc.oneof(
      fc.record({ do: fc.constant("type" as const), text: word }),
      fc.record({ do: fc.constant("save" as const) }),
      fc.record({ do: fc.constant("answer" as const) }),
    );
    fc.assert(
      fc.property(fc.array(step, { maxLength: 12 }), (steps) => {
        const h = renderHook((p: { saved: string }) => useEditable(p.saved), {
          initialProps: { saved: "a" },
        });
        const waiting: string[] = [];
        let typed: string | null = null;
        let lastSaved = "a";
        for (const s of steps) {
          if (s.do === "type") {
            typed = s.text;
            act(() => h.result.current.type(s.text));
          } else if (s.do === "save") {
            lastSaved = h.result.current.text.trim();
            waiting.push(lastSaved);
            typed = null;
            act(() => h.result.current.sent(h.result.current.text));
          } else {
            const saved = waiting.shift();
            if (saved !== undefined) h.rerender({ saved });
          }
          if (typed !== null)
            expect(h.result.current.text.trim()).toBe(typed.trim());
        }
        // once everything is answered, the box shows what was saved last
        const last = waiting.pop();
        if (last !== undefined) h.rerender({ saved: last });
        if (typed === null)
          expect(h.result.current.text.trim()).toBe(lastSaved);
        h.unmount();
      }),
    );
  });
});

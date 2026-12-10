//! Property tests for the fixed stale-search-result bug (#689).
import { act, cleanup, renderHook } from "@testing-library/react";
import fc from "fast-check";
import { afterEach, describe, it, vi } from "vitest";
import { api } from "../../lib/api";
import { usePaletteData } from "./usePaletteData";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

const query = fc.constantFrom("a", "b", "c", " a ", "d");
const plan = fc.array(
  fc.record({ q: query, wait: fc.integer({ min: 0, max: 700 }) }),
  { minLength: 1, maxLength: 6 },
);

describe("usePaletteData properties", () => {
  // bug: 9935282e
  it("never shows the conversations of one query under another, whatever order the answers come in", async () => {
    await fc.assert(
      fc.asyncProperty(plan, async (steps) => {
        vi.useFakeTimers();
        vi.spyOn(api, "bots").mockResolvedValue([]);
        vi.spyOn(api, "search").mockImplementation(async (q: string) => [
          // slower answers for the letters later in the alphabet: they land after newer queries
          { kind: "title", thread_id: q.trim().charCodeAt(0) } as never,
        ]);
        vi.spyOn(api, "threadById").mockImplementation(
          (id: number) =>
            new Promise((done) =>
              setTimeout(
                () =>
                  done({
                    id,
                    bot_id: 1,
                    title: `for ${String.fromCharCode(id)}`,
                    updated_ms: 0,
                  } as never),
                (id % 7) * 100,
              ),
            ),
        );
        const { result, rerender } = renderHook(
          ({ q }) => usePaletteData(true, q, () => {}),
          { initialProps: { q: "" } },
        );
        let ok = true;
        const check = (q: string) => {
          const want = q.trim();
          for (const th of result.current.threads) {
            if (want === "" || !th.label.endsWith(want)) ok = false;
          }
        };
        for (const s of steps) {
          rerender({ q: s.q });
          check(s.q);
          await act(async () => {
            await vi.advanceTimersByTimeAsync(s.wait);
          });
          check(s.q);
        }
        cleanup();
        vi.restoreAllMocks();
        vi.useRealTimers();
        return ok;
      }),
      { numRuns: 40 },
    );
  });
});

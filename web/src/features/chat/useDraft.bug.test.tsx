//! Property tests for the fixed draft-follows-the-thread bug (#689).
import { act, cleanup, renderHook } from "@testing-library/react";
import fc from "fast-check";
import { afterEach, describe, it, vi } from "vitest";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { DRAFT_SAVE_MS, useDraft } from "./useDraft";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const typed = fc.array(fc.string({ minLength: 1, maxLength: 8 }), {
  minLength: 1,
  maxLength: 4,
});

describe("useDraft properties", () => {
  // bug: ece8a7ed
  it("what is typed before the thread has loaded goes with that thread and wins over its saved text", async () => {
    await fc.assert(
      fc.asyncProperty(
        typed,
        typed,
        fc.string({ maxLength: 6 }),
        async (before, after, saved) => {
          vi.useFakeTimers({ shouldAdvanceTime: true });
          const api = fakeApi({
            "GET /threads/:id/draft": { text: saved },
            "PUT /threads/:id/draft": { ok: true },
          });
          const { result, rerender } = renderHook(
            ({ id }: { id: number | null }) => useDraft(id),
            { initialProps: { id: null as number | null } },
          );
          for (const t of before) act(() => result.current.set(t));
          rerender({ id: 7 });
          await act(() => vi.advanceTimersByTimeAsync(10));
          const last = before[before.length - 1];
          const shownRight = result.current.text === last;
          for (const t of after) act(() => result.current.set(t));
          const final = after[after.length - 1];
          await act(() => vi.advanceTimersByTimeAsync(DRAFT_SAVE_MS + 10));
          const puts = api.called("PUT /threads/:id/draft");
          const savedRight =
            puts.length > 0 &&
            JSON.stringify(puts[puts.length - 1].body) ===
              JSON.stringify({ text: final });
          cleanup();
          vi.useRealTimers();
          return shownRight && savedRight && result.current.text === final;
        },
      ),
      { numRuns: 25 },
    );
  });
});

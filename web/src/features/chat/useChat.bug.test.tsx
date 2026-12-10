//! Property tests for the fixed send-while-loading bug (#689).
import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import fc from "fast-check";
import { afterEach, describe, it, vi } from "vitest";
import { mkPage, userItem } from "../../lib/chatKit.testutil";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { useChat } from "./useChat";

vi.mock("../../lib/eventStream", async (orig) =>
  (await import("../../lib/chatKit.testutil")).streamMock(await orig()),
);

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const sends = fc.array(
  fc.record({
    text: fc.string({ minLength: 1, maxLength: 8 }),
    mode: fc.constantFrom<"queue" | "now">("queue", "now"),
  }),
  { minLength: 1, maxLength: 4 },
);

describe("useChat properties", () => {
  // bug: 3f91b551
  it("every message sent while the thread is still loading goes out once, in order, when it is ready", async () => {
    await fc.assert(
      fc.asyncProperty(sends, async (list) => {
        const api = fakeApi({
          "GET /threads/:id/messages": mkPage({
            items: [userItem(1, "hi")],
            last_seq: 1,
            has_more: false,
          }),
          "POST /threads/:id/viewed": { ok: true },
          "POST /threads/:id/messages": {
            seq: 2,
            queued: false,
            duplicate: false,
          },
        });
        const { result } = renderHook(() => useChat(1, 7));
        for (const s of list) {
          await act(async () => {
            await result.current.send(s.text, s.mode);
          });
        }
        await waitFor(() =>
          api.called("POST /threads/:id/messages").length === list.length
            ? undefined
            : Promise.reject(new Error("not yet")),
        );
        const got = api.called("POST /threads/:id/messages").map((c) => ({
          text: (c.body as { text: string }).text,
          mode: (c.body as { mode: string }).mode,
        }));
        cleanup();
        return JSON.stringify(got) === JSON.stringify(list);
      }),
      { numRuns: 15 },
    );
  });
});

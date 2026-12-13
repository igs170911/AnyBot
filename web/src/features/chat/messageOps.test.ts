import fc from "fast-check";
import { afterEach, expect, it, vi } from "vitest";
import { saveNoteItem } from "./messageOps";

afterEach(() => vi.restoreAllMocks());

it("serializes the selected reply's origin even if delivery fails", () => {
  const send = vi
    .spyOn(globalThis, "fetch")
    .mockRejectedValue(new TypeError("offline"));
  const id = fc.integer({ min: 1 });
  fc.assert(
    fc.property(id, id, (threadId, seq) => {
      saveNoteItem("Reply", 3, threadId, seq).run();
      const body = send.mock.calls.at(-1)?.[1]?.body;
      expect(JSON.parse(String(body))).toEqual({
        title: "Reply",
        body: "Reply",
        bot: 3,
        source_thread_id: threadId,
        source_event_seq: seq,
      });
    }),
  );
});

import { act, renderHook } from "@testing-library/react";
import fc from "fast-check";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { push } from "../../lib/chatKit.testutil";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import * as outbox from "./outbox";

vi.mock("../../lib/eventStream", async (orig) =>
  (await import("../../lib/chatKit.testutil")).streamMock(await orig()),
);

beforeEach(() => {
  outbox.resetOutbox();
  localStorage.clear();
});

const msg = (clientId: string, text = clientId) => ({
  clientId,
  text,
  mode: "queue" as const,
  failed: false,
});
const shown = (bot: number, thread?: number) => {
  const { result, unmount } = renderHook(() => outbox.useOutbox(bot, thread));
  const got = result.current;
  unmount();
  return got;
};
const bodyId = (b: unknown) => (b as { client_id: string }).client_id;

describe("the unsent messages", () => {
  // INV-chat-1
  it("what the server did not take is still there after a reload, in order; what it took is not", async () => {
    const plan = fc.array(
      fc.record({
        thread: fc.constantFrom(7, 8),
        text: fc.string({ minLength: 1, maxLength: 12 }),
        end: fc.constantFrom("ok", "refused", "unreachable", "duplicate"),
      }),
      { maxLength: 8 },
    );
    await fc.assert(
      fc.asyncProperty(plan, async (list) => {
        outbox.resetOutbox();
        fakeApi({
          "POST /threads/:id/messages": (b: unknown) => {
            const { end } = list[Number(bodyId(b))];
            if (end === "refused") return reply(500, {});
            if (end === "unreachable") throw new TypeError("offline");
            return { seq: 1, queued: false, duplicate: end === "duplicate" };
          },
        });
        for (const [i, m] of list.entries()) {
          outbox.keep(1, m.thread, msg(String(i), m.text));
          await outbox.post(m.thread, String(i));
        }
        vi.resetModules();
        const page = await import("./outbox");
        for (const thread of [7, 8]) {
          page.enter(1, thread, false);
          const { result, unmount } = renderHook(() =>
            page.useOutbox(1, thread),
          );
          expect(result.current.map((m) => [m.text, m.failed])).toEqual(
            list
              .filter(
                (m) =>
                  m.thread === thread &&
                  (m.end === "refused" || m.end === "unreachable"),
              )
              .map((m) => [m.text, true]),
          );
          unmount();
        }
        page.resetOutbox();
        outbox.resetOutbox();
        localStorage.clear();
      }),
      { numRuns: 40 },
    );
  });

  // FR-chat-10
  it("a message is let go when its event arrives, whether it started a turn or waits in the queue", () => {
    for (const kind of ["chat.user", "interject.queued"]) {
      outbox.keep(1, 7, msg(kind));
      act(() => push(kind, { text: "x" }, { client_id: "someone else" }));
      expect(shown(1, 7)).toHaveLength(1);
      act(() => push(kind, { text: "x" }, { client_id: kind }));
      expect(shown(1, 7)).toHaveLength(0);
    }
  });

  it("another tab's unsent messages stay in the storage", async () => {
    localStorage.setItem(
      "anybot.chat.unsent",
      JSON.stringify([{ ...msg("theirs"), to: "thread:9" }]),
    );
    fakeApi({
      "POST /threads/:id/messages": { seq: 1, queued: false, duplicate: false },
    });
    outbox.keep(1, 7, msg("mine"));
    await outbox.post(7, "mine");
    expect(localStorage.getItem("anybot.chat.unsent")).toContain("theirs");
    expect(localStorage.getItem("anybot.chat.unsent")).not.toContain("mine");
  });

  it("written before the Bot's thread was known: it goes with the thread found, or asks when another is opened", () => {
    outbox.keep(3, undefined, msg("a"));
    expect(shown(3)).toMatchObject([{ clientId: "a", failed: false }]);
    outbox.enter(3, 7, true);
    expect(shown(3, 7)).toMatchObject([{ clientId: "a", failed: false }]);
    expect(shown(3, 8)).toEqual([]);
    outbox.keep(3, undefined, msg("b"));
    outbox.enter(3, 8, false);
    expect(shown(3, 8)).toMatchObject([{ clientId: "b", failed: true }]);
  });

  it("broken storage is read as empty", () => {
    localStorage.setItem("anybot.chat.unsent", "{");
    outbox.enter(1, 7, false);
    localStorage.setItem("anybot.chat.unsent", '[1,{"clientId":"x"}]');
    outbox.enter(1, 7, false);
    expect(shown(1, 7)).toEqual([]);
  });
});

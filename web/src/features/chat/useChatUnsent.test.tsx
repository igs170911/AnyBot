import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { mkPage, push, userItem } from "../../lib/chatKit.testutil";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { useChat } from "./useChat";

vi.mock("../../lib/eventStream", async (orig) =>
  (await import("../../lib/chatKit.testutil")).streamMock(await orig()),
);

const sent = { seq: 2, queued: false, duplicate: false };
let down = true;
const server = (over = {}) =>
  fakeApi({
    "GET /threads/:id/messages": mkPage({
      items: [userItem(1, "hi")],
      last_seq: 1,
    }),
    "POST /threads/:id/viewed": { ok: true },
    "POST /threads/:id/messages": () => (down ? reply(500, {}) : sent),
    ...over,
  });
type At = { bot: number; thread?: number };
const open = (at: At, use = useChat) =>
  renderHook((p: At) => use(p.bot, p.thread), { initialProps: at });
type Chat = ReturnType<typeof open>["result"];
const ready = (r: Chat) => waitFor(() => expect(r.current.ready).toBe(true));
const texts = (r: Chat) => r.current.state.pending.map((p) => p.text);

beforeEach(() => {
  down = true;
  localStorage.clear();
  window.location.hash = "";
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("a message that did not go out", () => {
  it("is still there, with 重送, after looking at another conversation", async () => {
    const api = server();
    const { result, rerender } = open({ bot: 1, thread: 11 });
    await ready(result);
    await act(() => result.current.send("別弄丟我", "now"));
    rerender({ bot: 2, thread: 12 });
    await ready(result);
    expect(texts(result)).toEqual([]);
    rerender({ bot: 1, thread: 11 });
    await ready(result);
    expect(result.current.state.pending).toMatchObject([
      { text: "別弄丟我", mode: "now", failed: true },
    ]);
    down = false;
    const [m] = result.current.state.pending;
    await act(() => result.current.retry(m.clientId));
    const [first, again] = api.called("POST /threads/:id/messages");
    expect(again.path).toBe("/threads/11/messages");
    // the same id: the server keeps it once even if the first try did arrive
    expect(again.body).toEqual(first.body);
  });

  it("is still there after the page is loaded again, and gone once it is sent", async () => {
    server();
    const file = { id: "f1", name: "a.txt", bytes: 1, image: false, mime: "" };
    const before = open({ bot: 1, thread: 21 });
    await ready(before.result);
    await act(() => before.result.current.send("還沒送出", "queue", [file]));
    const reload = async () => {
      cleanup();
      vi.resetModules();
      const fresh = await import("./useChat");
      const page = open({ bot: 1, thread: 21 }, fresh.useChat);
      await ready(page.result);
      return page.result;
    };
    const page = await reload();
    expect(page.current.state.pending).toMatchObject([
      { text: "還沒送出", failed: true, files: [file] },
    ]);
    down = false;
    const [m] = page.current.state.pending;
    await act(() => page.current.retry(m.clientId));
    expect(texts(await reload())).toEqual([]);
  });

  it("goes out when its answer arrives after leaving, and does not show twice on return", async () => {
    let arrive = () => {};
    server({
      "POST /threads/:id/messages": async () => {
        await new Promise<void>((ok) => (arrive = ok));
        return sent;
      },
    });
    const { result, rerender } = open({ bot: 1, thread: 31 });
    await ready(result);
    act(() => void result.current.send("慢慢來", "queue"));
    const [m] = result.current.state.pending;
    rerender({ bot: 2, thread: 32 });
    await ready(result);
    act(() =>
      push(
        "chat.user",
        { text: "慢慢來" },
        { thread_id: 31, client_id: m.clientId },
      ),
    );
    rerender({ bot: 1, thread: 31 });
    await ready(result);
    await act(async () => arrive());
    expect(texts(result)).toEqual([]);
  });

  it("written while the conversation cannot be read, it waits and goes out after 重試", async () => {
    let broken = true;
    down = false;
    const api = server({
      "GET /threads/:id/messages": () =>
        broken ? reply(500, {}) : mkPage({ last_seq: 1 }),
    });
    const { result } = open({ bot: 1, thread: 41 });
    await waitFor(() => expect(result.current.loadError).not.toBe(""));
    await act(async () => void result.current.send("等一下", "queue"));
    await waitFor(() =>
      expect(result.current.state.pending[0]).toMatchObject({ failed: true }),
    );
    expect(api.called("POST /threads/:id/messages")).toHaveLength(0);
    broken = false;
    await act(async () => result.current.reload());
    await ready(result);
    expect(result.current.loadError).toBe("");
    await waitFor(() =>
      expect(api.called("POST /threads/:id/messages")).toHaveLength(1),
    );
  });

  it("can be thrown away", async () => {
    server();
    const { result } = open({ bot: 1, thread: 51 });
    await ready(result);
    await act(() => result.current.send("不要了", "queue"));
    act(() => result.current.discard(result.current.state.pending[0].clientId));
    expect(texts(result)).toEqual([]);
    expect(JSON.stringify({ ...localStorage })).not.toContain("不要了");
  });
});

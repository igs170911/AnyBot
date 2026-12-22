import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  botItem,
  mkPage,
  push,
  tapCount,
  userItem,
} from "../../lib/chatKit.testutil";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { resetOutbox } from "./outbox";
import { useChat } from "./useChat";

vi.mock("../../lib/eventStream", async (orig) =>
  (await import("../../lib/chatKit.testutil")).streamMock(await orig()),
);

beforeEach(() => {
  window.location.hash = "";
});
afterEach(() => {
  cleanup();
  resetOutbox();
  vi.unstubAllGlobals();
});

const base = () => ({
  "GET /threads/:id/messages": (_b: unknown, p: Record<string, string>) =>
    mkPage({ items: [userItem(1, "hi")], last_seq: 1, has_more: p.id === "7" }),
  "POST /threads/:id/viewed": { ok: true },
});

describe("useChat", () => {
  it("loads_the_thread_and_marks_it_viewed", async () => {
    const api = fakeApi(base());
    const { result } = renderHook(() => useChat(1, 7));
    await waitFor(() => expect(result.current.ready).toBe(true));
    expect(result.current.threadId).toBe(7);
    expect(result.current.state.items).toHaveLength(1);
    expect(api.called("POST /threads/:id/viewed")).toHaveLength(1);
  });

  it("without_thread_id_looks_up_latest_and_puts_it_in_address", async () => {
    fakeApi({ "GET /bots/:id/thread": { id: 42 } });
    renderHook(() => useChat(3));
    await waitFor(() => expect(window.location.hash).toBe("#/chat/3/42"));
  });

  it("missing_thread_falls_back_to_the_bots_latest", async () => {
    fakeApi({ "GET /threads/:id/messages": () => reply(404, {}) });
    renderHook(() => useChat(3, 99));
    await waitFor(() => expect(window.location.hash).toBe("#/chat/3"));
  });

  it("other_load_failure_shows_an_error", async () => {
    fakeApi({ "GET /threads/:id/messages": () => reply(500, {}) });
    const { result } = renderHook(() => useChat(3, 99));
    await waitFor(() => expect(result.current.loadError).not.toBe(""));
  });

  it("events_of_this_thread_update_state_and_others_are_ignored", async () => {
    fakeApi(base());
    const { result } = renderHook(() => useChat(1, 7));
    await waitFor(() => expect(result.current.ready).toBe(true));
    act(() => push("chat.user", { text: "other" }, { thread_id: 8 }));
    act(() => push("chat.user", { text: "mine" }, { thread_id: 7 }));
    act(() => push("provider.plan", {}, { thread_id: null }));
    const texts = result.current.state.items.map((i) =>
      "text" in i ? i.text : "",
    );
    expect(texts).toEqual(["hi", "mine"]);
  });

  it("send_posts_message_with_client_id_mode_and_files", async () => {
    const api = fakeApi({
      ...base(),
      "POST /threads/:id/messages": { seq: 2, queued: false, duplicate: false },
    });
    const { result } = renderHook(() => useChat(1, 7));
    await waitFor(() => expect(result.current.ready).toBe(true));
    const file = { id: "f1", name: "a.txt", bytes: 1, image: false, mime: "" };
    await act(() => result.current.send("hello", "now", [file]));
    const [call] = api.called("POST /threads/:id/messages");
    expect(call.path).toBe("/threads/7/messages");
    expect(call.body).toMatchObject({
      text: "hello",
      mode: "now",
      attachments: ["f1"],
    });
    expect(result.current.state.pending[0]).toMatchObject({ sent: true });
  });

  it("send_while_loading_goes_out_when_ready", async () => {
    const api = fakeApi({
      ...base(),
      "POST /threads/:id/messages": { seq: 2, queued: false, duplicate: false },
    });
    const { result } = renderHook(() => useChat(1, 7));
    await act(async () => {
      await result.current.send("early", "queue");
    });
    expect(result.current.state.pending).toHaveLength(1);
    await waitFor(() =>
      expect(api.called("POST /threads/:id/messages")).toHaveLength(1),
    );
    expect(api.called("POST /threads/:id/messages")[0].body).toMatchObject({
      text: "early",
    });
  });

  it("failed_send_is_marked_failed_and_retry_posts_again", async () => {
    let fail = true;
    const api = fakeApi({
      ...base(),
      "POST /threads/:id/messages": () =>
        fail ? reply(500, {}) : { seq: 2, queued: false, duplicate: false },
    });
    const { result } = renderHook(() => useChat(1, 7));
    await waitFor(() => expect(result.current.ready).toBe(true));
    await act(() => result.current.send("x", "queue"));
    expect(result.current.state.pending[0].failed).toBe(true);
    fail = false;
    const id = result.current.state.pending[0].clientId;
    await act(() => result.current.retry(id));
    expect(result.current.state.pending[0]).toMatchObject({
      failed: false,
      sent: true,
    });
    expect(api.called("POST /threads/:id/messages")).toHaveLength(2);
    await act(() => result.current.retry("unknown"));
    expect(api.called("POST /threads/:id/messages")).toHaveLength(2);
  });

  it("stop_returns_unread_messages_and_clears_queued", async () => {
    fakeApi({
      ...base(),
      "POST /threads/:id/stop": { stopped: true, returned: ["a", "b"] },
    });
    const { result } = renderHook(() => useChat(1, 7));
    expect(await result.current.stop()).toEqual([]);
    await waitFor(() => expect(result.current.ready).toBe(true));
    let back: string[] = [];
    await act(async () => {
      back = await result.current.stop();
    });
    expect(back).toEqual(["a", "b"]);
  });

  it("stop_failure_sets_error_and_returns_nothing", async () => {
    fakeApi({ ...base(), "POST /threads/:id/stop": () => reply(500, {}) });
    const { result } = renderHook(() => useChat(1, 7));
    await waitFor(() => expect(result.current.ready).toBe(true));
    let back: string[] = ["x"];
    await act(async () => {
      back = await result.current.stop();
    });
    expect(back).toEqual([]);
    expect(result.current.error).not.toBe("");
  });

  it("queue_and_turn_actions_call_the_matching_endpoints", async () => {
    const api = fakeApi({
      ...base(),
      "POST /threads/:id/queue/:seq/cancel": { ok: true },
      "POST /threads/:id/queue/:seq/now": { ok: true },
      "POST /threads/:id/regenerate": { ok: true },
      "POST /threads/:id/resend": { ok: true },
      "POST /threads/:id/decide": { ok: true },
      "POST /threads/:id/resume": { ok: true },
    });
    const { result } = renderHook(() => useChat(1, 7));
    expect(result.current.cancel(1)).toBeNull();
    await waitFor(() => expect(result.current.ready).toBe(true));
    await act(async () => {
      await result.current.cancel(5);
      await result.current.promote(6);
      await result.current.regenerate(true);
      await result.current.resend();
      await result.current.decide({ decision: "continue" });
      await result.current.resume();
    });
    expect(api.called("POST /threads/:id/queue/:seq/cancel")[0].path).toBe(
      "/threads/7/queue/5/cancel",
    );
    expect(api.called("POST /threads/:id/queue/:seq/now")[0].path).toBe(
      "/threads/7/queue/6/now",
    );
    expect(api.called("POST /threads/:id/regenerate")[0].url.search).toBe(
      "?fallback=true",
    );
    expect(api.called("POST /threads/:id/resend")[0].url.search).toBe("");
    expect(api.called("POST /threads/:id/decide")[0].body).toEqual({
      decision: "continue",
    });
    expect(api.called("POST /threads/:id/resume")).toHaveLength(1);
  });

  it("guarded_action_failure_shows_error", async () => {
    fakeApi({ ...base(), "POST /threads/:id/resend": () => reply(500, {}) });
    const { result } = renderHook(() => useChat(1, 7));
    await waitFor(() => expect(result.current.ready).toBe(true));
    await act(async () => {
      await result.current.resend();
    });
    expect(result.current.error).not.toBe("");
  });

  // FR-chat-22
  it("load_older_prepends_the_earlier_page_once", async () => {
    const api = fakeApi({
      "GET /threads/:id/messages": (_b: unknown, _p: unknown, url: URL) =>
        url.searchParams.has("before")
          ? mkPage({ items: [botItem(0, "old")], has_more: false })
          : mkPage({
              items: [userItem(5, "new")],
              has_more: true,
              next_before: 5,
              last_seq: 5,
            }),
      "POST /threads/:id/viewed": { ok: true },
    });
    const { result } = renderHook(() => useChat(1, 7));
    await waitFor(() => expect(result.current.ready).toBe(true));
    act(() => {
      result.current.loadOlder();
      result.current.loadOlder();
    });
    await waitFor(() => expect(result.current.state.items).toHaveLength(2));
    expect(result.current.state.hasMore).toBe(false);
    const olderCalls = api.calls.filter((c) => c.url.search === "?before=5");
    expect(olderCalls).toHaveLength(1);
  });

  it("unsubscribes_from_events_on_unmount", async () => {
    fakeApi(base());
    const { unmount } = renderHook(() => useChat(1, 7));
    expect(tapCount()).toBeGreaterThan(0);
    unmount();
    expect(tapCount()).toBe(0);
  });

  it("events_that_arrive_while_loading_are_applied_after_the_page", async () => {
    let release: () => void = () => {};
    const gate = new Promise<void>((r) => {
      release = r;
    });
    fakeApi({
      "GET /threads/:id/messages": async () => {
        await gate;
        return mkPage({ items: [userItem(1, "hi")], last_seq: 1 });
      },
      "POST /threads/:id/viewed": { ok: true },
    });
    const { result } = renderHook(() => useChat(1, 7));
    act(() => push("chat.user", { text: "during" }, { thread_id: 7 }));
    await act(async () => release());
    await waitFor(() => expect(result.current.ready).toBe(true));
    expect(
      result.current.state.items.map((i) => "text" in i && i.text),
    ).toEqual(["hi", "during"]);
  });
});

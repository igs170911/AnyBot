import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { emit } from "../../lib/events.testutil";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { thread } from "../../lib/fixtures.testutil";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

import { useThreads } from "./useThreads";

beforeEach(() => vi.useRealTimers());
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const page = (ids: number[], next: string | null) => ({
  threads: ids.map((i) => thread(i, 1)),
  next_before: next,
});

describe("useThreads", () => {
  it("loads the first page for the bot and reports more", async () => {
    const api = fakeApi({ "GET /bots/:id/threads": page([1, 2], "c2") });
    const { result } = renderHook(() => useThreads(1, false));
    await waitFor(() => expect(result.current.threads).toHaveLength(2));
    expect(result.current.hasMore).toBe(true);
    const u = api.called("GET /bots/:id/threads")[0].url;
    expect(u.searchParams.get("archived")).toBe("false");
    expect(u.searchParams.get("limit")).toBe("30");
  });

  it("does nothing without a bot", () => {
    const api = fakeApi({});
    const { result } = renderHook(() => useThreads(undefined, false));
    expect(result.current.threads).toEqual([]);
    expect(api.calls).toHaveLength(0);
  });

  // FR-thr-7
  it("more() appends the next page without duplicates, using the cursor", async () => {
    const api = fakeApi({
      "GET /bots/:id/threads": (_b: unknown, _p: unknown, url: URL) =>
        url.searchParams.get("before")
          ? page([2, 3], null)
          : page([1, 2], "c2"),
    });
    const { result } = renderHook(() => useThreads(1, false));
    await waitFor(() => expect(result.current.hasMore).toBe(true));
    await act(() => result.current.more());
    expect(result.current.threads.map((t) => t.id)).toEqual([1, 2, 3]);
    expect(result.current.hasMore).toBe(false);
    expect(
      api.called("GET /bots/:id/threads")[1].url.searchParams.get("before"),
    ).toBe("c2");
    await act(() => result.current.more());
    expect(api.called("GET /bots/:id/threads")).toHaveLength(2);
  });

  it("a failed more() is silent and can be retried", async () => {
    let fail = false;
    fakeApi({
      "GET /bots/:id/threads": (_b: unknown, _p: unknown, url: URL) => {
        if (url.searchParams.get("before"))
          return fail ? reply(500, { error: "x" }) : page([9], null);
        return page([1], "c");
      },
    });
    const { result } = renderHook(() => useThreads(1, false));
    await waitFor(() => expect(result.current.hasMore).toBe(true));
    fail = true;
    await act(() => result.current.more());
    expect(result.current.threads).toHaveLength(1);
    fail = false;
    await act(() => result.current.more());
    expect(result.current.threads).toHaveLength(2);
  });

  it("a load error is exposed and cleared by the next good refresh", async () => {
    let fail = true;
    fakeApi({
      "GET /bots/:id/threads": () =>
        fail ? reply(500, { error: "down" }) : page([1], null),
    });
    const { result } = renderHook(() => useThreads(1, true));
    await waitFor(() => expect(result.current.error).not.toBe(""));
    fail = false;
    await act(() => result.current.refresh());
    expect(result.current.error).toBe("");
    expect(result.current.threads).toHaveLength(1);
  });

  it("a thread event refreshes the list after it settles; unrelated events do not", async () => {
    let n = 1;
    const api = fakeApi({
      "GET /bots/:id/threads": () =>
        page(
          Array.from({ length: n }, (_, i) => i + 1),
          null,
        ),
    });
    const { result } = renderHook(() => useThreads(1, false));
    await waitFor(() => expect(result.current.threads).toHaveLength(1));
    n = 2;
    // the refresh settles for a moment; fake time steps past it instead of sleeping
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      emit("something.else", { thread_id: 1 });
      emit("turn.ended", { thread_id: null });
      await act(() => vi.advanceTimersByTimeAsync(1000));
      expect(api.called("GET /bots/:id/threads")).toHaveLength(1);
      act(() => emit("thread.titled", { thread_id: 1 }));
      await act(() => vi.advanceTimersByTimeAsync(1000));
    } finally {
      vi.useRealTimers();
    }
    await waitFor(() => expect(result.current.threads).toHaveLength(2));
  });
});

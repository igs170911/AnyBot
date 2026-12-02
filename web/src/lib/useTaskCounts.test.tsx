import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ServerEvent } from "./api";

let tap: (e: ServerEvent) => void = () => {};
const off = vi.fn();
vi.mock("./eventStream", () => ({
  onServerEvent: (fn: (e: ServerEvent) => void) => {
    tap = fn;
    return off;
  },
}));

import { fakeApi, reply } from "./fakeApi.testutil";
import { useTaskCounts } from "./useTaskCounts";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});
const kind = (k: string) => ({ kind: k }) as ServerEvent;

describe("useTaskCounts", () => {
  // FR-act-12
  it("loads_counts_then_refreshes_once_after_a_burst_of_watched_events", async () => {
    let n = 0;
    const api = fakeApi({
      "GET /tasks/counts": () => ({ waiting: ++n, running: 0 }),
    });
    const { result, unmount } = renderHook(() => useTaskCounts());
    await waitFor(() => expect(result.current.waiting).toBe(1));
    vi.useFakeTimers();
    act(() => {
      tap(kind("turn.start"));
      tap(kind("gate.ask"));
      tap(kind("unrelated"));
    });
    await act(() => vi.advanceTimersByTimeAsync(300));
    expect(api.called("GET /tasks/counts")).toHaveLength(2);
    expect(result.current.waiting).toBe(2);
    unmount();
    expect(off).toHaveBeenCalled();
  });

  it("an_unwatched_event_asks_nothing_and_a_failure_keeps_old_counts", async () => {
    const api = fakeApi({ "GET /tasks/counts": () => reply(500, {}) });
    const { result } = renderHook(() => useTaskCounts());
    await waitFor(() => expect(api.calls).toHaveLength(1));
    vi.useFakeTimers();
    act(() => tap(kind("bot.update")));
    await act(() => vi.advanceTimersByTimeAsync(500));
    expect(api.calls).toHaveLength(1);
    expect(result.current).toEqual({ waiting: 0, running: 0 });
  });
});

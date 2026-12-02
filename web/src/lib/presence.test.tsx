import { cleanup, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeApi } from "./fakeApi.testutil";
import { usePresence } from "./presence";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

function page(visible: boolean, focus: boolean) {
  vi.spyOn(document, "visibilityState", "get").mockReturnValue(
    visible ? "visible" : "hidden",
  );
  vi.spyOn(document, "hasFocus").mockReturnValue(focus);
}
const sent = (api: ReturnType<typeof fakeApi>) =>
  api.called("PUT /push/presence").map((c) => c.body);

describe("usePresence", () => {
  it("reports_the_thread_while_visible_and_focused", async () => {
    page(true, true);
    const api = fakeApi({ "PUT /push/presence": {} });
    renderHook(() => usePresence(7));
    expect(sent(api)).toEqual([{ thread_id: 7 }]);
  });

  it("reports_none_when_hidden_or_no_thread_is_open", () => {
    page(false, true);
    const api = fakeApi({ "PUT /push/presence": {} });
    renderHook(() => usePresence(7));
    renderHook(() => usePresence(undefined));
    expect(sent(api)).toEqual([{ thread_id: null }, { thread_id: null }]);
  });

  it("sends_on_focus_changes_only_when_the_state_changed", () => {
    page(true, true);
    const api = fakeApi({ "PUT /push/presence": {} });
    renderHook(() => usePresence(3));
    window.dispatchEvent(new Event("focus"));
    expect(sent(api)).toHaveLength(1);
    page(true, false);
    window.dispatchEvent(new Event("blur"));
    page(false, false);
    document.dispatchEvent(new Event("visibilitychange"));
    expect(sent(api)).toEqual([{ thread_id: 3 }, { thread_id: null }]);
  });

  it("heartbeats_while_a_thread_is_shown_and_stops_on_unmount", () => {
    vi.useFakeTimers();
    page(true, true);
    const api = fakeApi({ "PUT /push/presence": {} });
    const { unmount } = renderHook(() => usePresence(3));
    vi.advanceTimersByTime(20_000);
    expect(sent(api)).toHaveLength(3);
    unmount();
    vi.advanceTimersByTime(20_000);
    expect(sent(api)).toHaveLength(3);
  });

  it("no_heartbeat_while_not_active", () => {
    vi.useFakeTimers();
    page(false, false);
    const api = fakeApi({ "PUT /push/presence": {} });
    renderHook(() => usePresence(3));
    vi.advanceTimersByTime(30_000);
    expect(sent(api)).toHaveLength(1);
  });
});

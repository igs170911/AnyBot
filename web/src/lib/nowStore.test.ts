import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { emit } from "./events.testutil";
import { fakeApi, reply } from "./fakeApi.testutil";
import { nowFlow, nowOf, nowThread, nowWaiting } from "./now.testutil";
import { needsYou, refreshNow, useNow, waitingCount } from "./nowStore";

vi.mock(
  "./eventStream",
  async () => (await import("./events.testutil")).eventStreamMock,
);

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const lost = { kind: "auth_invalid", message: "x", provider_id: null };

describe("nowStore", () => {
  it("reads once for everyone who looks, and again when something may wait", async () => {
    const api = fakeApi({ "GET /now": nowOf({ waiting: [nowWaiting(1)] }) });
    const a = renderHook(() => useNow());
    const b = renderHook(() => useNow());
    await waitFor(() => expect(waitingCount(a.result.current.now)).toBe(1));
    expect(b.result.current).toBe(a.result.current);
    expect(api.called("GET /now")).toHaveLength(1);
    api.on("GET /now", nowOf());
    act(() => {
      emit("text.delta");
      emit("gate.answered");
      emit("turn.ended");
    });
    await waitFor(() => expect(waitingCount(a.result.current.now)).toBe(0));
    expect(api.called("GET /now")).toHaveLength(2);
  });

  it("keeps what it had when a read fails, and forgets it when nobody looks", async () => {
    const api = fakeApi({ "GET /now": nowOf({ flows: [nowFlow(1)] }) });
    const a = renderHook(() => useNow());
    await waitFor(() => expect(a.result.current.now).not.toBeNull());
    api.on("GET /now", () => reply(500));
    await act(() => refreshNow());
    expect(a.result.current.failed).toBe(true);
    expect(waitingCount(a.result.current.now)).toBe(1);
    a.unmount();
    const b = renderHook(() => useNow());
    expect(b.result.current.now).toBeNull();
  });

  it("asks for the page first when something waits or did not get done unseen", () => {
    expect(needsYou(nowOf())).toBe(false);
    expect(needsYou(nowOf({ running: [nowThread(1)] }))).toBe(false);
    expect(needsYou(nowOf({ waiting: [nowWaiting(1)] }))).toBe(true);
    expect(needsYou(nowOf({ flows: [nowFlow(1)] }))).toBe(true);
    const failed = (unseen: boolean) =>
      nowOf({
        recent: [nowThread(1, { status: "failed", unseen, error: lost })],
      });
    expect(needsYou(failed(true))).toBe(true);
    expect(needsYou(failed(false))).toBe(false);
    expect(needsYou(nowOf({ recent: [nowThread(1, { unseen: true })] }))).toBe(
      false,
    );
  });
});

import {
  act,
  cleanup,
  configure,
  renderHook,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";

const push = vi.hoisted(() => ({
  supported: vi.fn(() => true),
  enable: vi.fn(),
  disable: vi.fn(),
}));
vi.mock("../../lib/push", () => ({
  pushSupported: push.supported,
  enablePush: push.enable,
  disablePush: push.disable,
}));

import { useNotify } from "./useNotify";

configure({ asyncUtilTimeout: 5000 });

beforeEach(() => {
  vi.stubGlobal("isSecureContext", true);
  vi.stubGlobal("matchMedia", () => ({ matches: false }));
  vi.stubGlobal("Notification", { permission: "granted" });
  push.supported.mockReturnValue(true);
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe("useNotify", () => {
  it("reads the saved status: subscribed with granted permission is on", async () => {
    fakeApi({
      "GET /push/subscription": {
        subscribed: true,
        kinds: { done: false, ask: true, approve: true },
      },
    });
    const { result } = renderHook(() => useNotify());
    await waitFor(() => expect(result.current.state).toBe("on"));
    expect(result.current.kinds.done).toBe(false);
  });

  it("is http state and never asks the server when not secure", () => {
    vi.stubGlobal("isSecureContext", false);
    const api = fakeApi({});
    const { result } = renderHook(() => useNotify());
    expect(result.current.state).toBe("http");
    expect(api.calls).toHaveLength(0);
  });

  it("is unsupported when the browser has no push", () => {
    push.supported.mockReturnValue(false);
    const { result } = renderHook(() => useNotify());
    expect(result.current.state).toBe("unsupported");
  });

  it("toggle on enables push, stores the permission and reloads the status", async () => {
    vi.stubGlobal("Notification", { permission: "default" });
    const api = fakeApi({
      "GET /push/subscription": {
        subscribed: false,
        kinds: { done: true, ask: true, approve: true },
      },
    });
    push.enable.mockImplementation(async () => {
      api.on("GET /push/subscription", {
        subscribed: true,
        kinds: { done: true, ask: true, approve: true },
      });
      return "granted";
    });
    const { result } = renderHook(() => useNotify());
    await waitFor(() =>
      expect(api.called("GET /push/subscription")).toHaveLength(1),
    );
    expect(result.current.state).toBe("off");
    await act(() => result.current.toggle(true));
    await waitFor(() => expect(result.current.state).toBe("on"));
    expect(push.enable).toHaveBeenCalled();
  });

  it("a denied permission becomes the blocked state", async () => {
    vi.stubGlobal("Notification", { permission: "default" });
    fakeApi({
      "GET /push/subscription": {
        subscribed: false,
        kinds: { done: true, ask: true, approve: true },
      },
    });
    push.enable.mockResolvedValue("denied");
    const { result } = renderHook(() => useNotify());
    await act(() => result.current.toggle(true));
    expect(result.current.state).toBe("blocked");
  });

  it("toggle off disables push; a failure shows its message", async () => {
    fakeApi({
      "GET /push/subscription": {
        subscribed: true,
        kinds: { done: true, ask: true, approve: true },
      },
    });
    const { result } = renderHook(() => useNotify());
    await waitFor(() => expect(result.current.state).toBe("on"));
    await act(() => result.current.toggle(false));
    expect(push.disable).toHaveBeenCalled();
    expect(result.current.state).toBe("off");
    push.enable.mockRejectedValue(new Error("no key"));
    await act(() => result.current.toggle(true));
    expect(result.current.message).toBe("no key");
    push.enable.mockRejectedValue("weird");
    await act(() => result.current.toggle(true));
    expect(result.current.message).toBe(t("notify.failed"));
    expect(result.current.busy).toBe(false);
  });

  it("setKind saves the whole set of kinds", async () => {
    const api = fakeApi({
      "GET /push/subscription": {
        subscribed: true,
        kinds: { done: true, ask: true, approve: true },
      },
      "PUT /push/kinds": { kinds: {} },
    });
    const { result } = renderHook(() => useNotify());
    await waitFor(() => expect(result.current.state).toBe("on"));
    await act(() => result.current.setKind("ask", false));
    expect(api.called("PUT /push/kinds")[0].body).toEqual({
      done: true,
      ask: false,
      approve: true,
    });
    expect(result.current.kinds.ask).toBe(false);
  });

  it("sendTest posts and says it was sent; a server error is shown", async () => {
    const api = fakeApi({
      "GET /push/subscription": {
        subscribed: true,
        kinds: { done: true, ask: true, approve: true },
      },
      "POST /push/test": { sent: true },
    });
    const { result } = renderHook(() => useNotify());
    await act(() => result.current.sendTest());
    expect(api.called("POST /push/test")).toHaveLength(1);
    expect(result.current.message).toBe(t("notify.sent"));
    api.on("POST /push/test", () => reply(500, { error: "x" }));
    await act(() => result.current.sendTest());
    expect(result.current.message).not.toBe(t("notify.sent"));
    expect(result.current.message).not.toBe("");
  });
});

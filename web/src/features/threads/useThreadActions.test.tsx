import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { thread } from "../../lib/fixtures.testutil";
import { currentToasts, resetToasts } from "../../ui/toastStore";
import { startThread, useThreadActions } from "./useThreadActions";

beforeEach(() => {
  window.location.hash = "#/chat/1/5";
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

describe("useThreadActions", () => {
  it("startThread creates a thread and opens it", async () => {
    const api = fakeApi({ "POST /bots/:id/threads": thread(42, 3) });
    await startThread(3);
    expect(api.called("POST /bots/:id/threads")[0].path).toBe(
      "/bots/3/threads",
    );
    expect(window.location.hash).toBe("#/chat/3/42");
  });

  it("rename sends the title and refreshes", async () => {
    const api = fakeApi({ "PUT /threads/:id": thread(5, 1) });
    const refresh = vi.fn(() => Promise.resolve());
    const { result } = renderHook(() => useThreadActions(1, 5, refresh));
    await act(async () =>
      result.current.actions.rename(thread(5, 1), "New name"),
    );
    expect(api.called("PUT /threads/:id")[0].body).toEqual({
      title: "New name",
    });
    expect(refresh).toHaveBeenCalled();
  });

  it("archiving the open thread leaves it; archiving another stays", async () => {
    const api = fakeApi({ "PUT /threads/:id": thread(5, 1) });
    const { result } = renderHook(() =>
      useThreadActions(1, 5, () => Promise.resolve()),
    );
    await act(async () => result.current.actions.archive(thread(6, 1)));
    expect(window.location.hash).toBe("#/chat/1/5");
    await act(async () => result.current.actions.archive(thread(5, 1)));
    expect(api.called("PUT /threads/:id")[1].body).toEqual({ archived: true });
    expect(window.location.hash).toBe("#/chat/1");
  });

  it("restore unarchives", async () => {
    const api = fakeApi({ "PUT /threads/:id": thread(5, 1) });
    const { result } = renderHook(() =>
      useThreadActions(1, undefined, () => Promise.resolve()),
    );
    await act(async () => result.current.actions.restore(thread(5, 1)));
    expect(api.called("PUT /threads/:id")[0].body).toEqual({ archived: false });
  });

  // FR-thr-14
  it("remove deletes at once and leaves the open thread; 復原 comes back", async () => {
    const api = fakeApi({
      "DELETE /threads/:id": { ok: true },
      "POST /threads/:id/restore": thread(5, 1),
    });
    const { result } = renderHook(() =>
      useThreadActions(1, 5, () => Promise.resolve()),
    );
    await act(async () => result.current.actions.remove(thread(5, 1)));
    expect(api.called("DELETE /threads/:id")[0].path).toBe("/threads/5");
    expect(window.location.hash).toBe("#/chat/1");
    await act(async () => currentToasts()[0]?.undo?.());
    expect(window.location.hash).toBe("#/chat/1/5");
  });

  it("a failing call sets a problem and skips the refresh", async () => {
    fakeApi({ "PUT /threads/:id": () => reply(500, { error: "x" }) });
    const refresh = vi.fn(() => Promise.resolve());
    const { result } = renderHook(() => useThreadActions(1, 5, refresh));
    await act(async () => result.current.actions.rename(thread(5, 1), "n"));
    expect(result.current.problem).not.toBe("");
    expect(refresh).not.toHaveBeenCalled();
  });
});

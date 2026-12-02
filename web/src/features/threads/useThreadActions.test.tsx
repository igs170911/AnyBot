import { act, cleanup, configure, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { thread } from "../shell/fixtures.testutil";
import { startThread, useThreadActions } from "./useThreadActions";

configure({ asyncUtilTimeout: 5000 });

beforeEach(() => {
  window.location.hash = "#/chat/1/5";
});
afterEach(() => {
  cleanup();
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

  it("remove asks first, then deletes on confirm and leaves the open thread", async () => {
    const api = fakeApi({ "DELETE /threads/:id": { ok: true } });
    const { result } = renderHook(() =>
      useThreadActions(1, 5, () => Promise.resolve()),
    );
    act(() => result.current.actions.remove(thread(5, 1)));
    expect(result.current.confirm?.id).toBe(5);
    expect(api.called("DELETE /threads/:id")).toHaveLength(0);
    await act(async () => result.current.removeConfirmed());
    expect(api.called("DELETE /threads/:id")[0].path).toBe("/threads/5");
    expect(result.current.confirm).toBeNull();
    expect(window.location.hash).toBe("#/chat/1");
  });

  it("a failing call sets a problem and skips the refresh", async () => {
    fakeApi({ "PUT /threads/:id": () => reply(500, { error: "x" }) });
    const refresh = vi.fn(() => Promise.resolve());
    const { result } = renderHook(() => useThreadActions(1, 5, refresh));
    await act(async () => result.current.actions.rename(thread(5, 1), "n"));
    expect(result.current.problem).not.toBe("");
    expect(refresh).not.toHaveBeenCalled();
  });

  it("removeConfirmed with nothing pending does nothing", async () => {
    const api = fakeApi({});
    const { result } = renderHook(() =>
      useThreadActions(1, 5, () => Promise.resolve()),
    );
    await act(async () => result.current.removeConfirmed());
    expect(api.calls).toHaveLength(0);
  });
});

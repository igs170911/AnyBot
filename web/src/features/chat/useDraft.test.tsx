import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { useLayoutEffect } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { DRAFT_SAVE_MS, useDraft } from "./useDraft";

beforeEach(() => vi.useFakeTimers({ shouldAdvanceTime: true }));
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const routes = (saved = "") => ({
  "GET /threads/:id/draft": { text: saved },
  "PUT /threads/:id/draft": { ok: true },
});

describe("useDraft", () => {
  it("shows_the_saved_draft_of_the_thread", async () => {
    fakeApi(routes("half written"));
    const { result } = renderHook(() => useDraft(7));
    await waitFor(() => expect(result.current.text).toBe("half written"));
  });

  it("what_is_typed_the_moment_the_box_appears_is_kept", async () => {
    fakeApi(routes());
    const { result, rerender } = renderHook(
      ({ id }: { id: number | null }) => {
        const draft = useDraft(id);
        const { set } = draft;
        // the box is on the page now, the effects that run later have not
        useLayoutEffect(() => set("again"), [set]);
        return draft;
      },
      { initialProps: { id: null as number | null } },
    );
    expect(result.current.text).toBe("again");
    // and it goes with the conversation once that is read
    rerender({ id: 7 });
    expect(result.current.text).toBe("again");
  });

  it("typing_saves_after_a_pause_with_one_request", async () => {
    const api = fakeApi(routes());
    const { result } = renderHook(() => useDraft(7));
    await waitFor(() =>
      expect(api.called("GET /threads/:id/draft")).toHaveLength(1),
    );
    act(() => result.current.set("a"));
    act(() => result.current.set((p) => `${p}b`));
    expect(result.current.text).toBe("ab");
    expect(api.called("PUT /threads/:id/draft")).toHaveLength(0);
    await act(() => vi.advanceTimersByTimeAsync(DRAFT_SAVE_MS + 10));
    const puts = api.called("PUT /threads/:id/draft");
    expect(puts).toHaveLength(1);
    expect(puts[0].body).toEqual({ text: "ab" });
  });

  it("text_typed_while_loading_wins_over_the_saved_one", async () => {
    const api = fakeApi(routes("old"));
    const { result } = renderHook(() => useDraft(7));
    act(() => result.current.set("typed"));
    await act(() => vi.advanceTimersByTimeAsync(10));
    expect(result.current.text).toBe("typed");
    expect(api.called("GET /threads/:id/draft")).toHaveLength(1);
  });

  it("leaving_the_thread_saves_pending_text_at_once", async () => {
    const api = fakeApi(routes());
    const { result, unmount } = renderHook(() => useDraft(7));
    await waitFor(() =>
      expect(api.called("GET /threads/:id/draft")).toHaveLength(1),
    );
    act(() => result.current.set("bye"));
    unmount();
    expect(api.called("PUT /threads/:id/draft")[0].body).toEqual({
      text: "bye",
    });
  });

  it("clear_empties_the_box_and_the_saved_draft", async () => {
    const api = fakeApi(routes("keep"));
    const { result } = renderHook(() => useDraft(7));
    await waitFor(() => expect(result.current.text).toBe("keep"));
    act(() => result.current.clear());
    expect(result.current.text).toBe("");
    expect(api.called("PUT /threads/:id/draft")[0].body).toEqual({ text: "" });
    await act(() => vi.advanceTimersByTimeAsync(DRAFT_SAVE_MS + 10));
    expect(api.called("PUT /threads/:id/draft")).toHaveLength(1);
  });

  it("text_typed_before_the_thread_is_known_goes_with_it", async () => {
    const api = fakeApi(routes());
    const { result, rerender } = renderHook(({ id }) => useDraft(id), {
      initialProps: { id: null as number | null },
    });
    act(() => result.current.set("early"));
    rerender({ id: 9 });
    expect(result.current.text).toBe("early");
    await act(() => vi.advanceTimersByTimeAsync(DRAFT_SAVE_MS + 10));
    const [put] = api.called("PUT /threads/:id/draft");
    expect(put.path).toBe("/threads/9/draft");
    expect(put.body).toEqual({ text: "early" });
  });

  it("switching_threads_loads_the_other_threads_draft", async () => {
    fakeApi({
      "GET /threads/:id/draft": (_b: unknown, p: Record<string, string>) => ({
        text: `draft ${p.id}`,
      }),
      "PUT /threads/:id/draft": { ok: true },
    });
    const { result, rerender } = renderHook(({ id }) => useDraft(id), {
      initialProps: { id: 1 },
    });
    await waitFor(() => expect(result.current.text).toBe("draft 1"));
    rerender({ id: 2 });
    await waitFor(() => expect(result.current.text).toBe("draft 2"));
  });
});

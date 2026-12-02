import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useInfinite } from "./useInfinite";

type Obs = {
  cb: (e: { isIntersecting: boolean }[]) => void;
  el?: Element;
  off: boolean;
};
let observers: Obs[] = [];
const stubObserver = () => {
  observers = [];
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      o: Obs;
      constructor(cb: Obs["cb"]) {
        this.o = { cb, off: false };
        observers.push(this.o);
      }
      observe(el: Element) {
        this.o.el = el;
      }
      disconnect() {
        this.o.off = true;
      }
    },
  );
};
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const pages: Record<string, { items: number[]; next: string | null }> = {
  first: { items: [1, 2], next: "b" },
  b: { items: [3], next: null },
};
const fetcher = () => vi.fn(async (c: string | null) => pages[c ?? "first"]);

describe("useInfinite", () => {
  it("loads_the_first_page_and_the_next_when_the_end_is_seen", async () => {
    stubObserver();
    const f = fetcher();
    const { result } = renderHook(() => useInfinite("k", f));
    expect(result.current.loading).toBe(true);
    await waitFor(() => expect(result.current.items).toEqual([1, 2]));
    expect(result.current.done).toBe(false);
    act(() => result.current.sentinel(document.createElement("div")));
    const live = observers.filter((o) => !o.off).at(-1);
    await act(async () => live?.cb([{ isIntersecting: true }]));
    await waitFor(() => expect(result.current.items).toEqual([1, 2, 3]));
    expect(f.mock.calls.map((c) => c[0])).toEqual([null, "b"]);
    expect(result.current.done).toBe(true);
  });

  it("ignores_an_observer_report_when_the_end_is_not_visible", async () => {
    stubObserver();
    const f = fetcher();
    const { result } = renderHook(() => useInfinite("k", f));
    await waitFor(() => expect(result.current.items).toHaveLength(2));
    act(() => result.current.sentinel(document.createElement("div")));
    await act(async () => observers.at(-1)?.cb([{ isIntersecting: false }]));
    expect(f).toHaveBeenCalledTimes(1);
  });

  it("a_failed_page_sets_failed_and_reload_starts_over", async () => {
    stubObserver();
    let fail = true;
    const f = vi.fn(async () => {
      if (fail) throw new Error("x");
      return { items: [9], next: null };
    });
    const { result } = renderHook(() => useInfinite("k", f));
    await waitFor(() => expect(result.current.failed).toBe(true));
    expect(result.current.loading).toBe(false);
    fail = false;
    act(() => result.current.reload());
    await waitFor(() => expect(result.current.items).toEqual([9]));
    expect(result.current.failed).toBe(false);
  });

  it("a_new_key_starts_over_and_drops_the_old_answer", async () => {
    stubObserver();
    let release: (v: { items: string[]; next: null }) => void = () => {};
    const f = vi.fn((_c: null) =>
      f.mock.calls.length === 1
        ? new Promise<{ items: string[]; next: null }>((r) => {
            release = r;
          })
        : Promise.resolve({ items: ["new"], next: null }),
    );
    const { result, rerender } = renderHook(({ k }) => useInfinite(k, f), {
      initialProps: { k: "a" },
    });
    rerender({ k: "b" });
    await waitFor(() => expect(result.current.items).toEqual(["new"]));
    await act(async () => release({ items: ["old"], next: null }));
    expect(result.current.items).toEqual(["new"]);
  });
});

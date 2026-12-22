import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import fc from "fast-check";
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

  it("whatever happens while you look, what is shown never disappears and ends up current", async () => {
    stubObserver();
    const step = fc.constantFrom("add", "reload", "more", "answer", "break");
    await fc.assert(
      fc.asyncProperty(fc.array(step, { maxLength: 14 }), async (steps) => {
        // newest first, two a page; the cursor is the last number seen
        let rows = [3, 2, 1];
        let broken = false;
        const waiting: (() => void)[] = [];
        const answer = async () => {
          await act(async () => waiting.shift()?.());
        };
        const f = async (after: number | null) => {
          await new Promise<void>((done) => waiting.push(done));
          if (broken) throw new Error("x");
          const rest = rows.filter((n) => after === null || n < after);
          const items = rest.slice(0, 2);
          return { items, next: rest.length > 2 ? items[1] : null };
        };
        const h = renderHook(() => useInfinite("k", f));
        act(() => h.result.current.sentinel(document.createElement("div")));
        await answer();
        let most = h.result.current.items.length;
        expect(most).toBe(2);
        const settle = async () => {
          while (waiting.length > 0) await answer();
        };
        for (const s of steps) {
          if (s === "add") rows = [rows[0] + 1, ...rows];
          else if (s === "reload") act(() => h.result.current.reload());
          else if (s === "break") {
            broken = !broken;
          } else if (s === "answer") await answer();
          else {
            const o = observers.filter((x) => !x.off).at(-1);
            await act(async () => o?.cb([{ isIntersecting: true }]));
          }
          const n = h.result.current.items.length;
          expect(n).toBeGreaterThanOrEqual(most);
          most = n;
        }
        broken = false;
        await settle();
        act(() => h.result.current.reload());
        await settle();
        const { items, failed, loading } = h.result.current;
        expect(items).toEqual(rows.slice(0, items.length));
        expect(items.length).toBeGreaterThanOrEqual(most);
        expect([failed, loading]).toEqual([false, false]);
        h.unmount();
      }),
      { numRuns: 60 },
    );
  });
});

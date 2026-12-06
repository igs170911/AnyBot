import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { LayoutJob } from "./layout.worker";
import { savedPlaces, useLayout } from "./useLayout";

afterEach(() => {
  vi.unstubAllGlobals();
  localStorage.clear();
});

const job: LayoutJob = {
  ids: [1, 2],
  groups: [0, 1],
  saved: [],
  springs: [[0, 1, 1]],
  ticks: 5,
};

describe("useLayout", () => {
  it("without_workers_lays_out_at_once", async () => {
    const { result } = renderHook(() => useLayout(job));
    await waitFor(() => expect(result.current?.length).toBe(4));
  });

  it("with_a_worker_takes_each_step_and_keeps_the_final_places", () => {
    let made: {
      onmessage?: (e: MessageEvent) => void;
      posted?: unknown;
      terminated: boolean;
    } = { terminated: false };
    class FakeWorker {
      onmessage?: (e: MessageEvent) => void;
      terminated = false;
      constructor() {
        made = this;
      }
      postMessage(m: unknown) {
        made.posted = m;
      }
      terminate() {
        this.terminated = true;
      }
    }
    vi.stubGlobal("Worker", FakeWorker);
    const { result, unmount } = renderHook(() => useLayout(job));
    expect(made.posted).toEqual(job);
    act(() => {
      made.onmessage?.({
        data: { xy: new Float32Array([1.4, 2.6, 3, 4]), done: false },
      } as MessageEvent);
    });
    expect(result.current?.[0]).toBeCloseTo(1.4);
    expect(savedPlaces()).toEqual([]);
    act(() => {
      made.onmessage?.({
        data: { xy: new Float32Array([1.4, 2.6, 3, 4]), done: true },
      } as MessageEvent);
    });
    expect(savedPlaces()).toEqual([
      [1, 1, 3],
      [2, 3, 4],
    ]);
    unmount();
    expect(made.terminated).toBe(true);
  });

  it("savedPlaces_survives_bad_storage", () => {
    localStorage.setItem("memory-map-places", "{nope");
    expect(savedPlaces()).toEqual([]);
    localStorage.setItem("memory-map-places", '{"a":1}');
    expect(savedPlaces()).toEqual([]);
  });

  it("a_null_job_gives_nothing", () => {
    const { result } = renderHook(() => useLayout(null));
    expect(result.current).toBeNull();
  });
});

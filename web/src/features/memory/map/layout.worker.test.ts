import { afterEach, describe, expect, it, vi } from "vitest";
import type { LayoutJob, LayoutStep } from "./layout.worker";

afterEach(() => vi.restoreAllMocks());

describe("layout worker", () => {
  it("answers_a_job_with_places_and_ends_with_done", async () => {
    const sent: LayoutStep[] = [];
    vi.spyOn(self, "postMessage").mockImplementation(((m: LayoutStep) => {
      sent.push(m);
    }) as typeof self.postMessage);
    await import("./layout.worker");
    const job: LayoutJob = {
      ids: [1, 2, 3],
      groups: [0, 1, 1],
      saved: [[2, 10, 10]],
      springs: [[0, 1, 1]],
      ticks: 8,
    };
    (self.onmessage as (e: MessageEvent<LayoutJob>) => void)({
      data: job,
    } as MessageEvent<LayoutJob>);
    expect(sent.length).toBeGreaterThan(0);
    expect(sent.at(-1)?.done).toBe(true);
    expect(sent.at(-1)?.xy.length).toBe(6);
    expect(sent.slice(0, -1).every((s) => !s.done)).toBe(true);
  });
});

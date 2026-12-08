import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { emit } from "../../lib/events.testutil";
import { LIT_MS, useLit } from "./useLit";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

afterEach(() => vi.useRealTimers());

describe("useLit", () => {
  // FR-wf-22
  it("lights what a Bot changed in this workflow for 2 s", () => {
    vi.useFakeTimers();
    const { result } = renderHook(() => useLit(3));
    act(() => emit("flow.changed", { body: { flow_id: 4, touched: [2] } }));
    expect(result.current.size).toBe(0);
    act(() => emit("flow.changed", { body: { flow_id: 3 } }));
    expect(result.current.size).toBe(0);
    act(() => emit("flow.changed", { body: { flow_id: 3, touched: [2, 5] } }));
    expect([...result.current]).toEqual([2, 5]);
    act(() => vi.advanceTimersByTime(LIT_MS + 1));
    expect(result.current.size).toBe(0);
  });
});

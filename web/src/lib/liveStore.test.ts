import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { closeLive, openLive, useLive } from "./liveStore";

afterEach(() => act(() => closeLive()));

describe("liveStore", () => {
  it("opens_and_closes_the_drawer", () => {
    const { result } = renderHook(() => useLive());
    expect(result.current).toBe(false);
    act(() => openLive());
    expect(result.current).toBe(true);
    act(() => closeLive());
    expect(result.current).toBe(false);
  });
});

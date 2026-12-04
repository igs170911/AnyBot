import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { chooseLive, closeLive, openLive, useLive } from "./liveStore";

afterEach(() => act(() => closeLive()));

describe("liveStore", () => {
  it("opens_on_the_one_asked_for_switches_and_forgets_on_close", () => {
    const { result } = renderHook(() => useLive());
    expect(result.current).toEqual({ open: false, want: null });
    act(() => openLive());
    expect(result.current).toEqual({ open: true, want: null });
    act(() => openLive("screen"));
    expect(result.current.want).toBe("screen");
    act(() => chooseLive("browser"));
    expect(result.current.want).toBe("browser");
    act(() => closeLive());
    expect(result.current).toEqual({ open: false, want: null });
  });
});

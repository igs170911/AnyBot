import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import {
  chooseLive,
  closeLive,
  openBrowserLive,
  openLive,
  openScreenLive,
  useLive,
} from "./liveStore";

afterEach(() => act(() => closeLive()));

describe("liveStore", () => {
  it("opens_on_a_screen_or_the_browser_and_remembers_the_last_one", () => {
    const { result } = renderHook(() => useLive());
    expect(result.current.open).toBe(false);
    act(() => openScreenLive(3));
    expect(result.current).toEqual({ open: true, kind: "screen", machine: 3 });
    act(() => closeLive());
    expect(result.current.open).toBe(false);
    // the ⋯ menu opens on what was shown last
    act(() => openLive());
    expect(result.current).toEqual({ open: true, kind: "screen", machine: 3 });
    act(() => chooseLive("browser"));
    act(() => closeLive());
    act(() => openLive());
    expect(result.current.kind).toBe("browser");
    act(() => openBrowserLive());
    expect(result.current.kind).toBe("browser");
  });
});

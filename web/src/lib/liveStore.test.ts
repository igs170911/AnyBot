import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import {
  chooseLive,
  closeLive,
  followBot,
  openLive,
  useLive,
} from "./liveStore";

afterEach(() => act(() => closeLive()));

describe("liveStore", () => {
  it("opens_following_the_bot_keeps_a_pick_for_the_turn_and_forgets_on_close", () => {
    const { result } = renderHook(() => useLive());
    expect(result.current).toEqual({ open: false, pick: null });
    act(() => openLive());
    expect(result.current).toEqual({ open: true, pick: null });
    act(() => chooseLive("browser"));
    expect(result.current.pick).toBe("browser");
    // the turn ended: the drawer follows the Bot again
    act(() => followBot());
    expect(result.current).toEqual({ open: true, pick: null });
    act(() => chooseLive("screen:1"));
    act(() => closeLive());
    expect(result.current).toEqual({ open: false, pick: null });
  });
});

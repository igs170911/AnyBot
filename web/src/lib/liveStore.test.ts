import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import {
  chooseLive,
  closeLive,
  followBot,
  openLive,
  pinLive,
  showLive,
  unpinLive,
  useLive,
} from "./liveStore";

afterEach(() => act(() => closeLive()));

describe("liveStore", () => {
  it("opens_following_the_bot_keeps_a_pick_for_the_turn_and_forgets_on_close", () => {
    const { result } = renderHook(() => useLive());
    expect(result.current).toEqual({ open: false, pick: null, pin: null });
    act(() => openLive());
    expect(result.current).toEqual({ open: true, pick: null, pin: null });
    act(() => chooseLive("browser"));
    expect(result.current.pick).toBe("browser");
    // the turn ended: the drawer follows the Bot again
    act(() => followBot());
    expect(result.current).toEqual({ open: true, pick: null, pin: null });
    act(() => chooseLive("screen:1"));
    act(() => closeLive());
    expect(result.current).toEqual({ open: false, pick: null, pin: null });
  });

  // FR-scr-14
  it("a_pin_stays_when_the_bot_goes_on_and_is_remembered_until_it_is_let_go_or_closed", () => {
    const { result } = renderHook(() => useLive());
    act(() => pinLive({ thread: 5, source: "screen:2" }));
    expect(result.current).toEqual({
      open: true,
      pick: null,
      pin: { thread: 5, source: "screen:2" },
    });
    expect(localStorage.getItem("anybot.live.pin")).toBe(
      '{"thread":5,"source":"screen:2"}',
    );
    // choosing another picture moves the pin; a turn ending changes nothing
    act(() => chooseLive("browser"));
    act(() => followBot());
    expect(result.current.pin).toEqual({ thread: 5, source: "browser" });
    expect(result.current.pick).toBeNull();
    act(() => unpinLive());
    expect(result.current).toEqual({ open: true, pick: null, pin: null });
    expect(localStorage.getItem("anybot.live.pin")).toBeNull();
    act(() => pinLive({ thread: 6, source: "browser" }));
    act(() => closeLive());
    expect(result.current.pin).toBeNull();
    expect(localStorage.getItem("anybot.live.pin")).toBeNull();
  });

  // #670
  it("a_handed_over_step_opens_its_picture_but_leaves_a_pin_alone", () => {
    const { result } = renderHook(() => useLive());
    act(() => showLive("browser"));
    expect(result.current).toEqual({ open: true, pick: "browser", pin: null });
    act(() => closeLive());
    act(() => pinLive({ thread: 7, source: "screen:1" }));
    act(() => showLive("browser"));
    expect(result.current.pin).toEqual({ thread: 7, source: "screen:1" });
    expect(result.current.pick).toBeNull();
    act(() => closeLive());
  });

  it("works_without_storage", () => {
    const { result } = renderHook(() => useLive());
    const set = Storage.prototype.setItem;
    Storage.prototype.setItem = () => {
      throw new Error("blocked");
    };
    try {
      act(() => pinLive({ thread: 1, source: "browser" }));
      expect(result.current.pin).toEqual({ thread: 1, source: "browser" });
    } finally {
      Storage.prototype.setItem = set;
    }
  });
});

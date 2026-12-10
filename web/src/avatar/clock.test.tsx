import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { TICK_MS } from "./clock";
import { PixelBot } from "./PixelBot";

const FACE = { shape: "squircle", color: "#ffc8dd", accessory: null } as const;

function motion(reduce: boolean) {
  vi.stubGlobal("matchMedia", () => ({
    matches: reduce,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("avatar clock", () => {
  // FR-bot-3
  it("one_timer_moves_the_frames_and_stops_with_the_last_avatar", () => {
    motion(false);
    const { container, unmount } = render(
      <PixelBot shape="squircle" color="#ffc8dd" face={FACE} state="think" />,
    );
    const first = container.innerHTML;
    act(() => vi.advanceTimersByTime(TICK_MS));
    expect(container.innerHTML).not.toBe(first);
    unmount();
    expect(vi.getTimerCount()).toBe(0);
  });

  it("with_motion_off_the_first_frame_stays_and_no_timer_runs", () => {
    motion(true);
    const { container } = render(
      <PixelBot shape="squircle" color="#ffc8dd" face={FACE} state="think" />,
    );
    const first = container.innerHTML;
    act(() => vi.advanceTimersByTime(TICK_MS * 3));
    expect(container.innerHTML).toBe(first);
    expect(vi.getTimerCount()).toBe(0);
  });
});

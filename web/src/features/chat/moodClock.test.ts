import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { FaceMood } from "./chatState";
import { DONE_MS, MoodClock } from "./moodClock";

describe("MoodClock", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  const make = () => {
    const seen: FaceMood[] = [];
    return { seen, clock: new MoodClock((m) => seen.push(m)) };
  };

  it("done_face_returns_to_idle_after_10s", () => {
    const { seen, clock } = make();
    clock.update("idle");
    clock.update("type");
    clock.update("done");
    expect(seen.at(-1)).toBe("done");
    vi.advanceTimersByTime(DONE_MS - 1);
    expect(seen.at(-1)).toBe("done");
    vi.advanceTimersByTime(1);
    expect(seen.at(-1)).toBe("idle");
  });

  it("old_done_is_idle_when_thread_opens", () => {
    const { seen, clock } = make();
    clock.update("done");
    expect(seen).toEqual([]);
  });

  it("fail_stays_until_next_turn", () => {
    const { seen, clock } = make();
    clock.update("think");
    clock.update("fail");
    vi.advanceTimersByTime(DONE_MS * 3);
    expect(seen.at(-1)).toBe("fail");
    clock.update("think");
    expect(seen.at(-1)).toBe("think");
  });
});

import { describe, expect, it } from "vitest";
import { FRAMES, frameCount, frameIndex, frameOf } from "./frames";
import { type Cell, spriteOf } from "./pix";
import { STATES } from "./states";

const FACE = { shape: "squircle", color: "#ffc8dd", accessory: null } as const;
const key = (c: Cell[]) => JSON.stringify(c);

describe("avatar frames", () => {
  // FR-bot-3
  it("every_state_has_two_to_four_frames_and_the_first_is_the_still_picture", () => {
    for (const s of STATES) {
      expect(frameCount(s)).toBeGreaterThanOrEqual(2);
      expect(frameCount(s)).toBeLessThanOrEqual(4);
      expect(FRAMES[s][0]).toEqual({});
      expect(key(spriteOf(FACE, s, 0))).toBe(key(spriteOf(FACE, s)));
    }
  });

  it("another_frame_draws_something_different", () => {
    for (const s of STATES) {
      const first = key(spriteOf(FACE, s, 0));
      const any = FRAMES[s].some((_, i) => key(spriteOf(FACE, s, i)) !== first);
      expect(any, s).toBe(true);
    }
  });

  it("the_clock_cycles_the_frames_and_motion_off_keeps_the_first", () => {
    const n = frameCount("think");
    expect([0, 1, 2, 3].map((t) => frameIndex("think", t, false))).toEqual(
      [0, 1, 2, 3].map((t) => t % n),
    );
    expect([0, 1, 2, 3].map((t) => frameIndex("think", t, true))).toEqual([
      0, 0, 0, 0,
    ]);
    expect(frameOf("think", n)).toEqual(frameOf("think", 0));
  });

  it("blink_shuts_the_eyes", () => {
    const blink = FRAMES.idle.findIndex((f) => f.blink);
    expect(key(spriteOf(FACE, "idle", blink))).not.toBe(
      key(spriteOf(FACE, "idle", 0)),
    );
  });
});

import type { State } from "./states";

/** What differs from the still picture in one frame of a state's animation. */
export type Frame = {
  /** Rows the props (bubble, zzz, sparks) move; negative is up. */
  prop?: number;
  /** Rows the whole bot moves. */
  bob?: number;
  /** Eyes drawn shut. */
  blink?: boolean;
};

const STILL: Frame = {};

/** 2 to 4 frames per state; the first is the still picture (what motion-off shows). */
export const FRAMES: Record<State, Frame[]> = {
  idle: [STILL, STILL, STILL, { blink: true }],
  think: [STILL, { prop: -1 }],
  read: [STILL, { prop: 1 }],
  web: [STILL, { prop: -1 }],
  shell: [STILL, { prop: 1 }],
  screen: [STILL, { prop: -1 }],
  wait: [STILL, { prop: -1 }, STILL, { blink: true }],
  stuck: [STILL, { prop: -1 }, STILL, { prop: 1 }],
  done: [STILL, { prop: -1 }, { bob: -1 }],
  fail: [STILL, { prop: 1 }],
  sleep: [STILL, { prop: -1, bob: 1 }, { prop: -2 }],
  type: [STILL, { prop: 1 }],
};

/** How many frames a state has. */
export function frameCount(state: State): number {
  return FRAMES[state].length;
}

/** The frame shown at a tick of the shared clock; with `still` (motion off) always the first. */
export function frameIndex(state: State, tick: number, still: boolean): number {
  return still ? 0 : tick % frameCount(state);
}

/** The frame's changes; an index past the end wraps. */
export function frameOf(state: State, index: number): Frame {
  const list = FRAMES[state];
  return list[((index % list.length) + list.length) % list.length] ?? STILL;
}

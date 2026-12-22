import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { MsePlayer, speedFor } from "./msePlayer";

const SPS = [0, 0, 0, 1, 0x67, 0x42, 0xc0, 0x28, 0xda, 1];
const PPS = [0, 0, 0, 1, 0x68, 0xce];
const KEY = new Uint8Array([...SPS, ...PPS, 0, 0, 0, 1, 0x65, 9]);
const NEXT = new Uint8Array([0, 0, 0, 1, 0x61, 5]);

/** A buffer that takes one piece at a time, as the browser's does. */
class Buffer extends EventTarget {
  updating = false;
  pieces: Uint8Array[] = [];
  removed: [number, number][] = [];
  refuse = false;
  appendBuffer(d: Uint8Array) {
    if (this.updating) throw new Error("still updating");
    if (this.refuse) throw new Error("quota");
    this.updating = true;
    this.pieces.push(d);
  }
  remove(a: number, b: number) {
    this.removed.push([a, b]);
  }
  done() {
    this.updating = false;
    this.dispatchEvent(new Event("updateend"));
  }
}

let buffer: Buffer;
const revoked = vi.fn();
beforeEach(() => {
  buffer = new Buffer();
  vi.stubGlobal(
    "MediaSource",
    class {
      readyState = "open";
      addSourceBuffer = () => buffer;
    },
  );
  URL.createObjectURL = () => "blob:x";
  URL.revokeObjectURL = revoked;
});
afterEach(() => vi.unstubAllGlobals());

/** A `<video>` that has pictures from `from` to `to` and shows `at`. */
function video(from: number, to: number, at: number) {
  const el = document.createElement("video");
  el.play = vi.fn(async () => undefined);
  el.load = vi.fn();
  let now = at;
  Object.defineProperties(el, {
    buffered: {
      get: () => ({ length: 1, start: () => from, end: () => to }),
    },
    currentTime: {
      get: () => now,
      set: (v: number) => {
        now = v;
      },
    },
  });
  return el;
}

describe("MsePlayer", () => {
  it("gives_the_browser_one_piece_at_a_time_and_describes_the_video_once", () => {
    const p = new MsePlayer(video(0, 1, 1), () => undefined);
    // nothing can start from a picture that builds on others
    p.push(NEXT, 0);
    expect(buffer.pieces.length).toBe(0);
    p.push(KEY, 0);
    p.push(NEXT, 20);
    p.push(KEY, 40);
    const names: string[] = [];
    for (let i = 0; i < 6; i++) {
      const last = buffer.pieces.at(-1);
      if (buffer.pieces.length > i && last)
        names.push(String.fromCharCode(...last.subarray(4, 8)));
      buffer.done();
    }
    expect(names).toEqual(["ftyp", "moof", "moof", "moof"]);
  });

  it("hurries_when_pictures_wait_and_goes_to_the_newest_start_when_far_behind", () => {
    expect([0, 0.04, 0.1, 0.5].map(speedFor)).toEqual([1, 1.2, 2, 8]);
    const el = video(0, 9, 1);
    const p = new MsePlayer(el, () => undefined);
    for (let i = 0; i < 4; i++) p.push(KEY, i * 1000 + 1);
    buffer.done();
    expect(el.playbackRate).toBe(8);
    // three pictures were there before the last one to start from: 16 ms, then a second each
    expect(el.currentTime).toBeCloseTo(2.016, 2);
  });

  it("lets_go_of_old_pictures_but_never_of_what_the_next_ones_build_on", () => {
    const el = video(0, 60, 59.99);
    const p = new MsePlayer(el, () => undefined);
    p.push(KEY, 0);
    for (let i = 0; i < 6; i++) buffer.done();
    // the only picture to start from is the first
    expect(buffer.removed).toEqual([]);
    for (let i = 1; i <= 40; i++) p.push(i === 30 ? KEY : NEXT, i * 1000);
    for (let i = 0; i < 60; i++) buffer.done();
    expect(buffer.removed.length).toBeGreaterThan(0);
    for (const [, to] of buffer.removed) expect(to).toBeLessThanOrEqual(30);
  });

  it("says_once_that_it_cannot_go_on_when_the_browser_refuses", () => {
    const broken = vi.fn();
    const p = new MsePlayer(video(0, 1, 1), broken);
    buffer.refuse = true;
    p.push(KEY, 0);
    p.push(KEY, 1);
    expect(broken).toHaveBeenCalledTimes(1);
    expect(p.open).toBe(false);
    expect(revoked).toHaveBeenCalled();
  });
});

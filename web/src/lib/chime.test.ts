import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

/** A stand-in for the browser's audio: counts the notes it is asked to play. */
class FakeAudio {
  static made = 0;
  static notes: number[] = [];
  state: "running" | "suspended" = "suspended";
  currentTime = 0;
  destination = {};
  constructor() {
    FakeAudio.made += 1;
  }
  resume() {
    this.state = "running";
    return Promise.resolve();
  }
  createGain() {
    const param = {
      setValueAtTime: () => {},
      exponentialRampToValueAtTime: () => {},
    };
    const node = { gain: param, connect: () => node };
    return node;
  }
  createOscillator() {
    const osc = {
      type: "",
      frequency: { value: 0 },
      connect: (n: unknown) => n,
      start: () => FakeAudio.notes.push(osc.frequency.value),
      stop: () => {},
    };
    return osc;
  }
}

beforeEach(() => {
  vi.resetModules();
  FakeAudio.made = 0;
  FakeAudio.notes = [];
  vi.stubGlobal("AudioContext", FakeAudio);
  (window as unknown as { AudioContext: unknown }).AudioContext = FakeAudio;
});
afterEach(() => vi.unstubAllGlobals());

describe("chime", () => {
  it("is_silent_until_a_gesture_has_readied_the_sound", async () => {
    const { playChime, chimeReady } = await import("./chime");
    expect(chimeReady()).toBe(false);
    expect(playChime()).toBe(false);
    expect(FakeAudio.made).toBe(0);
  });

  it("plays_two_rising_notes_once_readied", async () => {
    const { playChime, primeChime } = await import("./chime");
    primeChime();
    expect(playChime()).toBe(true);
    expect(FakeAudio.notes).toHaveLength(2);
    const [first = 0, second = 0] = FakeAudio.notes;
    expect(second).toBeGreaterThan(first);
    // one audio context is kept, not one per chime
    playChime();
    expect(FakeAudio.made).toBe(1);
  });

  it("the_first_click_or_key_readies_the_sound_once", async () => {
    const { chimeReady, primeOnFirstGesture } = await import("./chime");
    const stop = primeOnFirstGesture();
    expect(chimeReady()).toBe(false);
    window.dispatchEvent(new Event("keydown"));
    expect(chimeReady()).toBe(true);
    window.dispatchEvent(new Event("pointerdown"));
    expect(FakeAudio.made).toBe(1);
    stop();
  });
});

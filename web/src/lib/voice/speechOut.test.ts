import { afterEach, describe, expect, it, vi } from "vitest";
import { SpeechOut, speechOutSupported } from "./speechOut";

class FakeUtterance {
  text: string;
  lang = "";
  rate = 1;
  onend: (() => void) | null = null;
  onerror: (() => void) | null = null;
  constructor(text: string) {
    this.text = text;
  }
}

function stubSynth() {
  const spoken: FakeUtterance[] = [];
  const cancel = vi.fn();
  const speak = vi.fn((u: FakeUtterance) => {
    spoken.push(u);
  });
  vi.stubGlobal("SpeechSynthesisUtterance", FakeUtterance);
  Object.defineProperty(window, "speechSynthesis", {
    configurable: true,
    value: { speak, cancel },
  });
  return { spoken, speak, cancel };
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("SpeechOut", () => {
  it("speaks queued sentences one by one and notifies speaking state", () => {
    const { spoken } = stubSynth();
    expect(speechOutSupported()).toBe(true);
    const states: boolean[] = [];
    const out = new SpeechOut({ onState: (s) => states.push(s) });

    out.enqueue("第一句。");
    out.enqueue("第二句。");
    expect(spoken).toHaveLength(1);
    expect(spoken[0].text).toBe("第一句。");
    expect(out.isSpeaking()).toBe(true);

    spoken[0].onend?.();
    expect(spoken).toHaveLength(2);
    expect(spoken[1].text).toBe("第二句。");

    spoken[1].onend?.();
    expect(out.isSpeaking()).toBe(false);
    expect(states).toEqual([true, false]);
  });

  it("cancels immediately on interrupt or mute", () => {
    const { spoken, cancel } = stubSynth();
    const out = new SpeechOut();
    out.enqueue("說一半。");
    out.enqueue("還沒說。");
    expect(out.isSpeaking()).toBe(true);

    out.cancel();
    expect(cancel).toHaveBeenCalledTimes(1);
    expect(out.isSpeaking()).toBe(false);
    // Stale onend from the cancelled utterance must not advance the queue
    spoken[0].onend?.();
    expect(spoken).toHaveLength(1);

    out.setMuted(true);
    out.enqueue("靜音時不念。");
    expect(spoken).toHaveLength(1);
  });
});

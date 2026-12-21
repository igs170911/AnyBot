import { afterEach, describe, expect, it, vi } from "vitest";
import {
  detectVoiceInputSupport,
  SpeechIn,
  type SpeechRecognitionErrorEventLike,
  type SpeechRecognitionEventLike,
  type SpeechRecognitionLike,
} from "./speechIn";

class FakeRecognition implements SpeechRecognitionLike {
  static last: FakeRecognition | null = null;
  continuous = false;
  interimResults = false;
  lang = "";
  onresult: ((e: SpeechRecognitionEventLike) => void) | null = null;
  onerror: ((e: SpeechRecognitionErrorEventLike) => void) | null = null;
  onend: (() => void) | null = null;
  started = 0;
  aborted = 0;
  constructor() {
    FakeRecognition.last = this;
  }
  start() {
    this.started += 1;
  }
  stop() {}
  abort() {
    this.aborted += 1;
  }
}

function setSecure(val: boolean) {
  Object.defineProperty(window, "isSecureContext", {
    configurable: true,
    value: val,
  });
}

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  FakeRecognition.last = null;
  setSecure(true);
});

describe("SpeechIn", () => {
  it("reports need_https on insecure origins and unsupported when API is missing", () => {
    setSecure(false);
    expect(detectVoiceInputSupport()).toBe("need_https");

    setSecure(true);
    vi.stubGlobal("SpeechRecognition", undefined);
    vi.stubGlobal("webkitSpeechRecognition", undefined);
    expect(detectVoiceInputSupport()).toBe("unsupported");

    vi.stubGlobal("webkitSpeechRecognition", FakeRecognition);
    expect(detectVoiceInputSupport()).toBe("ready");
  });

  it("streams interim text and auto-commits after silence timeout", () => {
    vi.useFakeTimers();
    setSecure(true);
    vi.stubGlobal("SpeechRecognition", FakeRecognition);

    const transcripts: string[] = [];
    const sent: string[] = [];
    const sin = new SpeechIn({
      silenceMs: 1000,
      onTranscript: (t) => transcripts.push(t),
      onUtterance: (t) => sent.push(t),
    });

    expect(sin.start()).toBe(true);
    const rec = FakeRecognition.last;
    expect(rec).not.toBeNull();

    rec?.onresult?.({
      resultIndex: 0,
      results: {
        length: 1,
        0: { isFinal: false, length: 1, 0: { transcript: "你好" } },
      },
    });
    expect(transcripts.at(-1)).toBe("你好");

    rec?.onresult?.({
      resultIndex: 0,
      results: {
        length: 1,
        0: { isFinal: true, length: 1, 0: { transcript: "你好嗎" } },
      },
    });
    expect(transcripts.at(-1)).toBe("你好嗎");
    expect(sent).toEqual([]);

    vi.advanceTimersByTime(1000);
    expect(sent).toEqual(["你好嗎"]);

    sin.stop();
    expect(rec?.aborted).toBe(1);
    expect(sin.isRunning()).toBe(false);
  });
});

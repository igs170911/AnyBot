import { getLang } from "../../i18n";

/** Native browser text-to-speech queue with instant interruption. */
export function speechOutSupported(): boolean {
  return (
    typeof window !== "undefined" &&
    "speechSynthesis" in window &&
    typeof window.speechSynthesis?.speak === "function" &&
    typeof SpeechSynthesisUtterance !== "undefined"
  );
}

export type SpeechOutOptions = {
  onState?: (speaking: boolean) => void;
  rate?: number;
};

/**
 * Lightweight sequential queue over `window.speechSynthesis`.
 * Speaks sentences as soon as they arrive from the SSE stream and supports
 * immediate cancellation when the user interrupts.
 */
export class SpeechOut {
  private queue: string[] = [];
  private active = false;
  private muted = false;
  private rate: number;
  private gen = 0;
  private onState?: (speaking: boolean) => void;

  constructor(opts: SpeechOutOptions = {}) {
    this.rate = opts.rate ?? 1.05;
    this.onState = opts.onState;
  }

  isSpeaking(): boolean {
    return this.active;
  }

  isMuted(): boolean {
    return this.muted;
  }

  setRate(rate: number): void {
    this.rate = Math.min(1.5, Math.max(0.75, rate));
  }

  setMuted(muted: boolean): void {
    this.muted = muted;
    if (muted) this.cancel();
  }

  enqueue(sentence: string): void {
    const text = sentence.trim();
    if (!text || this.muted || !speechOutSupported()) return;
    this.queue.push(text);
    if (!this.active) this.pump();
  }

  cancel(): void {
    this.gen += 1;
    this.queue = [];
    if (speechOutSupported()) {
      try {
        window.speechSynthesis.cancel();
      } catch {
        // Ignore browser quirks when canceling an idle synth
      }
    }
    this.setActive(false);
  }

  private setActive(next: boolean): void {
    if (this.active === next) return;
    this.active = next;
    this.onState?.(next);
  }

  private pump(): void {
    if (this.muted || !speechOutSupported()) {
      this.queue = [];
      this.setActive(false);
      return;
    }
    const next = this.queue.shift();
    if (!next) {
      this.setActive(false);
      return;
    }
    const token = this.gen;
    const utter = new SpeechSynthesisUtterance(next);
    utter.lang = getLang() === "en" ? "en-US" : "zh-TW";
    utter.rate = this.rate;
    const finish = () => {
      if (token !== this.gen) return;
      this.pump();
    };
    utter.onend = finish;
    utter.onerror = finish;
    this.setActive(true);
    try {
      window.speechSynthesis.speak(utter);
    } catch {
      finish();
    }
  }
}

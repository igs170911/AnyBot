import { getLang } from "../../i18n";

/** Minimal structural typing for Web Speech API `SpeechRecognition`. */
export interface SpeechRecognitionAlternativeLike {
  transcript: string;
}

export interface SpeechRecognitionResultLike {
  isFinal: boolean;
  length: number;
  [index: number]: SpeechRecognitionAlternativeLike;
}

export interface SpeechRecognitionEventLike {
  resultIndex: number;
  results: {
    length: number;
    [index: number]: SpeechRecognitionResultLike;
  };
}

export interface SpeechRecognitionErrorEventLike {
  error: string;
}

export interface SpeechRecognitionLike {
  continuous: boolean;
  interimResults: boolean;
  lang: string;
  onresult: ((e: SpeechRecognitionEventLike) => void) | null;
  onerror: ((e: SpeechRecognitionErrorEventLike) => void) | null;
  onend: (() => void) | null;
  start(): void;
  stop(): void;
  abort(): void;
}

export type SpeechRecognitionCtor = new () => SpeechRecognitionLike;

export type VoiceInputSupport = "ready" | "need_https" | "unsupported";

function recognitionCtor(): SpeechRecognitionCtor | null {
  if (typeof window === "undefined") return null;
  const w = window as unknown as Record<string, unknown>;
  const ctor = w.SpeechRecognition ?? w.webkitSpeechRecognition;
  return typeof ctor === "function" ? (ctor as SpeechRecognitionCtor) : null;
}

/**
 * Checks whether browser-native speech recognition can run here.
 * On LAN `http://` pages browsers block microphone access (`isSecureContext === false`),
 * so we distinguish that from browsers lacking Web Speech API support.
 */
export function detectVoiceInputSupport(): VoiceInputSupport {
  if (typeof window === "undefined") return "unsupported";
  if (window.isSecureContext === false) return "need_https";
  return recognitionCtor() ? "ready" : "unsupported";
}

export type SpeechInCallbacks = {
  /** Fired whenever interim or final transcript changes. */
  onTranscript: (text: string) => void;
  /** Fired when the user pauses long enough and the utterance should be sent. */
  onUtterance: (text: string) => void;
  /** Fired on fatal recognition errors (e.g. `not-allowed`). */
  onError?: (code: string) => void;
  /** Milliseconds of silence after speech before auto-sending (default 1200ms). */
  silenceMs?: number;
};

/**
 * Lightweight browser-native speech recognizer with silence-based auto-send.
 */
export class SpeechIn {
  private rec: SpeechRecognitionLike | null = null;
  private wanted = false;
  private finalBuf = "";
  private interimBuf = "";
  private timer: number | undefined;
  private readonly silenceMs: number;
  private readonly cb: SpeechInCallbacks;

  constructor(cb: SpeechInCallbacks) {
    this.cb = cb;
    this.silenceMs = cb.silenceMs ?? 1200;
  }

  isRunning(): boolean {
    return this.wanted;
  }

  start(): boolean {
    const Ctor = recognitionCtor();
    if (!Ctor || detectVoiceInputSupport() !== "ready") return false;
    if (this.wanted && this.rec) return true;
    this.wanted = true;
    this.finalBuf = "";
    this.interimBuf = "";
    this.spawn(Ctor);
    return true;
  }

  stop(): void {
    this.wanted = false;
    this.clearTimer();
    this.finalBuf = "";
    this.interimBuf = "";
    this.cb.onTranscript("");
    const rec = this.rec;
    this.rec = null;
    if (rec) {
      rec.onresult = null;
      rec.onerror = null;
      rec.onend = null;
      try {
        rec.abort();
      } catch {
        // Ignore already-stopped recognition
      }
    }
  }

  /** Immediately commit whatever transcript is buffered without waiting for silence. */
  flushNow(): void {
    this.clearTimer();
    const text = `${this.finalBuf} ${this.interimBuf}`
      .replace(/\s+/g, " ")
      .trim();
    this.finalBuf = "";
    this.interimBuf = "";
    this.cb.onTranscript("");
    if (text) this.cb.onUtterance(text);
  }

  private clearTimer(): void {
    if (this.timer !== undefined) {
      window.clearTimeout(this.timer);
      this.timer = undefined;
    }
  }

  private scheduleCommit(): void {
    this.clearTimer();
    this.timer = window.setTimeout(() => {
      this.timer = undefined;
      if (!this.wanted) return;
      this.flushNow();
    }, this.silenceMs);
  }

  private spawn(Ctor: SpeechRecognitionCtor): void {
    const rec = new Ctor();
    rec.continuous = true;
    rec.interimResults = true;
    rec.lang = getLang() === "en" ? "en-US" : "zh-TW";
    rec.onresult = (e) => {
      if (!this.wanted) return;
      let interim = "";
      for (let i = e.resultIndex; i < e.results.length; i += 1) {
        const res = e.results[i];
        const piece = res[0]?.transcript ?? "";
        if (!piece) continue;
        if (res.isFinal) {
          this.finalBuf = `${this.finalBuf} ${piece}`.trim();
        } else {
          interim = `${interim} ${piece}`.trim();
        }
      }
      this.interimBuf = interim;
      const combined = `${this.finalBuf} ${this.interimBuf}`
        .replace(/\s+/g, " ")
        .trim();
      this.cb.onTranscript(combined);
      if (combined) this.scheduleCommit();
    };
    rec.onerror = (e) => {
      if (!this.wanted) return;
      if (e.error === "no-speech" || e.error === "aborted") return;
      if (
        e.error === "not-allowed" ||
        e.error === "service-not-allowed" ||
        e.error === "audio-capture"
      ) {
        this.wanted = false;
        this.clearTimer();
      }
      this.cb.onError?.(e.error);
    };
    rec.onend = () => {
      if (!this.wanted || this.rec !== rec) return;
      try {
        rec.start();
      } catch {
        // Browser may reject immediate restart if permission revoked
        this.wanted = false;
      }
    };
    this.rec = rec;
    try {
      rec.start();
    } catch {
      this.wanted = false;
      this.rec = null;
      this.cb.onError?.("start-failed");
    }
  }
}

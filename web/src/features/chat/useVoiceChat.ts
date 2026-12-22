import { useCallback, useEffect, useRef, useState } from "react";
import { onServerEvent } from "../../lib/eventStream";
import { SentenceBuffer } from "../../lib/voice/sentenceBuffer";
import {
  detectVoiceInputSupport,
  SpeechIn,
  type VoiceInputSupport,
} from "../../lib/voice/speechIn";
import { SpeechOut, speechOutSupported } from "../../lib/voice/speechOut";

export type VoicePhase =
  | "off"
  | "listening"
  | "thinking"
  | "speaking"
  | "paused";

export type VoiceController = {
  active: boolean;
  phase: VoicePhase;
  transcript: string;
  muted: boolean;
  paused: boolean;
  bargeIn: boolean;
  inputSupport: VoiceInputSupport;
  ttsSupported: boolean;
  micDenied: boolean;
  open: () => void;
  close: () => void;
  toggle: () => void;
  toggleMute: () => void;
  togglePause: () => void;
  setBargeIn: (v: boolean) => void;
  interrupt: () => void;
  sendNow: () => void;
};

/**
 * Coordinates browser-native live voice chat for one thread:
 * streams `text.delta` into `SentenceBuffer` + `SpeechOut`, runs `SpeechIn`
 * with echo-safe half-duplex by default (or hands-free barge-in), and routes
 * utterances through the thread's `voice: true` fast path.
 */
export function useVoiceChat(opts: {
  threadId: number | null;
  running: boolean;
  onSend: (text: string, mode: "queue" | "now") => void;
  onStop: () => void;
}): VoiceController {
  const { threadId, running, onSend, onStop } = opts;
  const [active, setActive] = useState(false);
  const [muted, setMuted] = useState(false);
  const [paused, setPaused] = useState(false);
  const [bargeIn, setBargeIn] = useState(false);
  const [speaking, setSpeaking] = useState(false);
  const [transcript, setTranscript] = useState("");
  const [micDenied, setMicDenied] = useState(false);
  const [inputSupport, setInputSupport] = useState<VoiceInputSupport>(() =>
    detectVoiceInputSupport(),
  );
  const ttsSupported = speechOutSupported();

  const speechOut = useRef<SpeechOut | null>(null);
  const speechIn = useRef<SpeechIn | null>(null);
  const buffer = useRef(new SentenceBuffer());
  const sawDelta = useRef(false);
  const runningRef = useRef(running);
  runningRef.current = running;
  const activeRef = useRef(active);
  activeRef.current = active;
  const speakingRef = useRef(speaking);
  speakingRef.current = speaking;
  const bargeInRef = useRef(bargeIn);
  bargeInRef.current = bargeIn;
  const onSendRef = useRef(onSend);
  onSendRef.current = onSend;
  const onStopRef = useRef(onStop);
  onStopRef.current = onStop;

  if (!speechOut.current) {
    speechOut.current = new SpeechOut({ onState: setSpeaking });
  }

  // the turn heard last, and the one the person cut off: nothing more of that one is spoken
  const heard = useRef<number | null>(null);
  const cut = useRef<number | null>(null);
  const cutOff = useCallback(() => {
    cut.current = heard.current;
    buffer.current.reset();
    sawDelta.current = false;
    speechOut.current?.cancel();
  }, []);

  const interrupt = useCallback(() => {
    cutOff();
    if (runningRef.current) onStopRef.current();
  }, [cutOff]);

  const ensureSpeechIn = useCallback(() => {
    if (speechIn.current) return speechIn.current;
    speechIn.current = new SpeechIn({
      onTranscript: (text) => {
        setTranscript(text);
        // Hands-free headphone mode: user speaking immediately cuts off Bot audio
        if (
          text &&
          bargeInRef.current &&
          (speakingRef.current || runningRef.current)
        )
          cutOff();
      },
      onUtterance: (text) => {
        const clean = text.trim();
        if (!clean || !activeRef.current) return;
        cutOff();
        onSendRef.current(clean, runningRef.current ? "now" : "queue");
      },
      onError: (code) => {
        if (
          code === "not-allowed" ||
          code === "service-not-allowed" ||
          code === "audio-capture"
        ) {
          setMicDenied(true);
          setPaused(true);
        }
      },
    });
    return speechIn.current;
  }, [cutOff]);

  // Keep mic running only when voice chat is active in an open conversation, not paused, and either idle or barge-in enabled
  const shouldListen =
    active &&
    !paused &&
    inputSupport === "ready" &&
    (bargeIn || (!running && !speaking));

  useEffect(() => {
    const sin = ensureSpeechIn();
    // it stops with the conversation left (below) and starts again in the next one
    if (shouldListen && threadId !== null) sin.start();
    else sin.stop();
  }, [shouldListen, threadId, ensureSpeechIn]);

  // Keep muted state synced with SpeechOut
  useEffect(() => {
    speechOut.current?.setMuted(muted);
  }, [muted]);

  // Stream Bot text deltas into SpeechOut while voice mode is active
  useEffect(() => {
    if (!active || threadId === null) return;
    buffer.current.reset();
    sawDelta.current = false;
    return onServerEvent((ev) => {
      if (ev.thread_id !== threadId) return;
      if (ev.turn_id !== null) heard.current = ev.turn_id;
      if (ev.turn_id !== null && ev.turn_id === cut.current) return;
      if (ev.kind === "text.delta") {
        const body = ev.body as { text?: unknown };
        if (typeof body.text !== "string") return;
        sawDelta.current = true;
        for (const s of buffer.current.push(body.text)) {
          speechOut.current?.enqueue(s);
        }
      } else if (ev.kind === "text.done") {
        const body = ev.body as {
          text?: unknown;
          final?: unknown;
          interrupted?: unknown;
        };
        if (body.interrupted) {
          buffer.current.reset();
          sawDelta.current = false;
          return;
        }
        if (!sawDelta.current) {
          const full =
            typeof body.final === "string"
              ? body.final
              : typeof body.text === "string"
                ? body.text
                : "";
          if (full) {
            for (const s of buffer.current.push(full)) {
              speechOut.current?.enqueue(s);
            }
          }
        }
        for (const s of buffer.current.flush()) {
          speechOut.current?.enqueue(s);
        }
        sawDelta.current = false;
      } else if (ev.kind === "turn.ended") {
        for (const s of buffer.current.flush()) {
          speechOut.current?.enqueue(s);
        }
        sawDelta.current = false;
      }
    });
  }, [active, threadId]);

  // Teardown when switching threads or unmounting
  useEffect(() => {
    if (threadId === null) return;
    return () => {
      speechIn.current?.stop();
      speechOut.current?.cancel();
      buffer.current.reset();
    };
  }, [threadId]);

  const open = useCallback(() => {
    setInputSupport(detectVoiceInputSupport());
    setMicDenied(false);
    setPaused(false);
    setActive(true);
  }, []);

  const close = useCallback(() => {
    setActive(false);
    setTranscript("");
    speechIn.current?.stop();
    speechOut.current?.cancel();
    buffer.current.reset();
    sawDelta.current = false;
  }, []);

  const toggle = useCallback(() => {
    if (activeRef.current) close();
    else open();
  }, [open, close]);

  const sendNow = useCallback(() => {
    speechIn.current?.flushNow();
  }, []);

  const phase: VoicePhase = !active
    ? "off"
    : speaking
      ? "speaking"
      : running
        ? "thinking"
        : paused || inputSupport !== "ready"
          ? "paused"
          : "listening";

  return {
    active,
    phase,
    transcript,
    muted,
    paused,
    bargeIn,
    inputSupport,
    ttsSupported,
    micDenied,
    open,
    close,
    toggle,
    toggleMute: () => setMuted((m) => !m),
    togglePause: () => {
      setMicDenied(false);
      setPaused((p) => !p);
    },
    setBargeIn,
    interrupt,
    sendNow,
  };
}

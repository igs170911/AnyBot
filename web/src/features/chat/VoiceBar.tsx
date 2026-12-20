import {
  Hand,
  Mic,
  MicOff,
  PhoneOff,
  Send,
  Volume2,
  VolumeX,
} from "lucide-react";
import { useEffect } from "react";
import { useT } from "../../i18n";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import { type Status, StatusPill } from "../../ui/StatusPill";
import { Toggle } from "../../ui/Toggle";
import type { VoiceController, VoicePhase } from "./useVoiceChat";
import "./voice.css";

function pillStatus(phase: VoicePhase): Status {
  switch (phase) {
    case "listening":
      return "ok";
    case "thinking":
    case "speaking":
      return "running";
    case "paused":
      return "wait";
    case "off":
      return "untested";
    default: {
      const _never: never = phase;
      return _never;
    }
  }
}

/**
 * Compact live voice chat bar rendered right above the chat composer.
 * Uses browser-native SpeechRecognition + speechSynthesis for minimal resource usage.
 */
export function VoiceBar({ voice }: { voice: VoiceController }) {
  const t = useT();
  const busy = voice.phase === "speaking" || voice.phase === "thinking";

  // Press Space outside text inputs to cut in immediately while Bot is speaking/thinking
  useEffect(() => {
    if (!voice.active) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.code !== "Space" || e.repeat || e.metaKey || e.ctrlKey || e.altKey)
        return;
      const el = document.activeElement;
      if (
        el instanceof HTMLTextAreaElement ||
        el instanceof HTMLInputElement ||
        el instanceof HTMLButtonElement ||
        (el instanceof HTMLElement && el.isContentEditable)
      )
        return;
      if (voice.phase === "speaking" || voice.phase === "thinking") {
        e.preventDefault();
        voice.interrupt();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [voice]);

  if (!voice.active) return null;

  const phaseLabel =
    voice.phase === "listening"
      ? t("chat.voice.listening")
      : voice.phase === "thinking"
        ? t("chat.voice.thinking")
        : voice.phase === "speaking"
          ? t("chat.voice.speaking")
          : t("chat.voice.paused");

  const hint =
    voice.transcript ||
    (busy
      ? t("chat.voice.hintSpeak")
      : voice.inputSupport === "ready"
        ? t("chat.voice.hintListen")
        : t("chat.voice.hintTextOnly"));

  return (
    <section
      className="voice-bar"
      aria-label={t("chat.voice.title")}
      aria-live="polite"
    >
      <div className="voice-head">
        <div className="voice-state">
          <StatusPill status={pillStatus(voice.phase)}>{phaseLabel}</StatusPill>
          <span className="voice-line">{hint}</span>
        </div>
        <div className="voice-actions">
          {voice.transcript ? (
            <Button size="sm" variant="primary" onClick={voice.sendNow}>
              <Send size={14} aria-hidden="true" />
              {t("chat.voice.sendNow")}
            </Button>
          ) : null}
          {busy ? (
            <Button size="sm" onClick={voice.interrupt}>
              <Hand size={14} aria-hidden="true" />
              {t("chat.voice.interrupt")}
            </Button>
          ) : null}
          {voice.inputSupport === "ready" ? (
            <IconButton
              icon={voice.paused ? MicOff : Mic}
              label={t(
                voice.paused ? "chat.voice.resumeMic" : "chat.voice.pauseMic",
              )}
              onClick={voice.togglePause}
            />
          ) : null}
          <IconButton
            icon={voice.muted ? VolumeX : Volume2}
            label={t(voice.muted ? "chat.voice.unmute" : "chat.voice.mute")}
            onClick={voice.toggleMute}
          />
          <IconButton
            icon={PhoneOff}
            label={t("chat.voice.close")}
            onClick={voice.close}
          />
        </div>
      </div>

      {voice.inputSupport === "ready" ? (
        <div className="voice-foot">
          <div className="voice-barge">
            <Toggle
              label={t("chat.voice.bargeIn")}
              on={voice.bargeIn}
              onChange={voice.setBargeIn}
            />
            <span>{t("chat.voice.bargeIn")}</span>
          </div>
        </div>
      ) : null}

      {voice.inputSupport === "need_https" ? (
        <p className="voice-note">
          <span>{t("chat.voice.needHttps")}</span>{" "}
          <a href="#/manage/system">{t("chat.voice.openHttps")}</a>
        </p>
      ) : null}
      {voice.inputSupport === "unsupported" ? (
        <p className="voice-note">{t("chat.voice.unsupported")}</p>
      ) : null}
      {voice.micDenied ? (
        <p className="voice-note">{t("chat.voice.micDenied")}</p>
      ) : null}
      {!voice.ttsSupported ? (
        <p className="voice-note">{t("chat.voice.noTts")}</p>
      ) : null}
    </section>
  );
}

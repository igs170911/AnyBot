import { useEffect, useState } from "react";
import { type Key, t, useT } from "../../i18n";
import type { FaceMood } from "./chatState";

/** The keys of the old app's phrases, each list turning every 3 seconds. */
export const PHRASES = {
  think: ["chat.status.think1", "chat.status.think2", "chat.status.think3"],
  type: ["chat.status.type1", "chat.status.type2"],
} as const;

/** Seconds a phrase stays before the next one. */
export const PHRASE_MS = 3000;

const LABEL = {
  idle: "chat.status.idle",
  done: "chat.status.done",
  fail: "chat.status.fail",
} as const;

/**
 * What the Bot is doing, next to its face: while working a shimmering phrase
 * that changes every 3 seconds; otherwise a plain bold word, no motion. With nothing going on
 * the face says enough.
 */
export function StatusText(props: { mood: FaceMood; override?: string }) {
  useT();
  return <PlainStatus mood={props.mood} override={props.override} />;
}

function PlainStatus(props: { mood: FaceMood; override?: string }) {
  const { mood, override } = props;
  const list = mood === "think" || mood === "type" ? PHRASES[mood] : null;
  const [n, setN] = useState(0);
  useEffect(() => {
    setN(0);
    if (!list) return;
    const t = window.setInterval(() => setN((k) => k + 1), PHRASE_MS);
    return () => window.clearInterval(t);
  }, [list]);
  if (mood === "screen")
    return (
      <span className="shimmer">{override ?? t("chat.status.screen")}</span>
    );
  if (mood === "idle" && !override) return null;
  if (!list) return <b>{override ?? t(LABEL[mood as keyof typeof LABEL])}</b>;
  return (
    <span className="shimmer">
      {override ?? t(list[n % list.length] as Key)}
    </span>
  );
}

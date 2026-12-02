import { useEffect, useState } from "react";
import type { FaceMood } from "./chatState";

/** The old app's phrases, each list turning every 3 seconds. */
export const PHRASES = {
  think: ["正在思考", "正在琢磨", "正在整理思緒"],
  type: ["正在寫回覆", "正在整理回答"],
} as const;

/** Seconds a phrase stays before the next one. */
export const PHRASE_MS = 3000;

const LABEL = {
  idle: "待命",
  done: "完成",
  fail: "出錯了",
} as const;

/**
 * What the Bot is doing, next to its face: while working a shimmering phrase
 * that changes every 3 seconds; otherwise a plain bold word, no motion.
 */
export function StatusText(props: { mood: FaceMood; override?: string }) {
  const { mood, override } = props;
  const list = mood === "think" || mood === "type" ? PHRASES[mood] : null;
  const [n, setN] = useState(0);
  useEffect(() => {
    setN(0);
    if (!list) return;
    const t = window.setInterval(() => setN((k) => k + 1), PHRASE_MS);
    return () => window.clearInterval(t);
  }, [list]);
  if (!list) return <b>{override ?? LABEL[mood as keyof typeof LABEL]}</b>;
  return <span className="shimmer">{override ?? list[n % list.length]}</span>;
}

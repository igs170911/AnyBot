import { useSyncExternalStore } from "react";

/** A Bot a message may mention by name; `gone` Bots were deleted. */
export type MentionBot = { id: number; name: string; gone: boolean };
/** A piece of text: plain, or a mention of a Bot. */
export type MentionPart = string | { text: string; bot: MentionBot };

type Named = { id: number; name: string };

let current: MentionBot[] = [];
const listeners = new Set<() => void>();

/** The Bots the chat shell already loaded (and the deleted ones); no extra request per message. */
export function setMentionBots(live: Named[], gone: Named[]) {
  const liveIds = new Set(live.map((b) => b.id));
  const next = [
    ...live.map((b) => ({ id: b.id, name: b.name, gone: false })),
    ...gone
      .filter((b) => !liveIds.has(b.id))
      .map((b) => ({ id: b.id, name: b.name, gone: true })),
  ];
  // the Bot list reloads often: the same names must not re-render every message
  const same =
    next.length === current.length &&
    next.every((b, i) => {
      const c = current[i];
      return c?.id === b.id && c.name === b.name && c.gone === b.gone;
    });
  if (same) return;
  current = next;
  for (const l of listeners) l();
}

function subscribe(cb: () => void) {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

export function useMentionBots(): MentionBot[] {
  return useSyncExternalStore(subscribe, () => current);
}

const WORD = /[\p{L}\p{N}_]/u;
const LATIN = /[A-Za-z0-9_]/;

/** Does `name` end at a word edge in `text` (a Latin name must; 「@小研你好」 may still name 小研)? */
function endsCleanly(name: string, after: string | undefined): boolean {
  if (after === undefined) return true;
  const last = name.at(-1) ?? "";
  return !(LATIN.test(last) && WORD.test(after));
}

/** Splits text into plain pieces and 「@名字」 pieces of Bots (names match exactly, any case, longest first). */
export function splitMentions(text: string, bots: MentionBot[]): MentionPart[] {
  if (!text.includes("@") || bots.length === 0) return [text];
  const sorted = bots
    .filter((b) => b.name.trim() !== "")
    .sort((a, b) => b.name.length - a.name.length);
  const lower = text.toLowerCase();
  const out: MentionPart[] = [];
  let plain = 0;
  let i = 0;
  while (i < text.length) {
    const prev = text[i - 1];
    if (text[i] !== "@" || (prev !== undefined && WORD.test(prev))) {
      i += 1;
      continue;
    }
    const hit = sorted.find((b) => {
      const name = b.name.toLowerCase();
      return (
        lower.startsWith(name, i + 1) &&
        endsCleanly(name, text[i + 1 + name.length])
      );
    });
    if (!hit) {
      i += 1;
      continue;
    }
    const end = i + 1 + hit.name.length;
    if (plain < i) out.push(text.slice(plain, i));
    out.push({ text: text.slice(i, end), bot: hit });
    plain = end;
    i = end;
  }
  if (plain < text.length) out.push(text.slice(plain));
  return out;
}

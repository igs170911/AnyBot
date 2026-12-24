/** The person's own messages as places to go back to in a long conversation. */
import type { ChatItem } from "../../lib/api";
import { plainText } from "../../lib/plainText";
import { splitQuote } from "./quote";

export type Question = { seq: number; label: string };

/** Every message the person sent, oldest first, in one line each: its words, or the names of its files. */
export function questionsOf(items: ChatItem[]): Question[] {
  const out: Question[] = [];
  for (const i of items) {
    if (i.kind !== "user" || i.asked_by) continue;
    const { quote, rest } = splitQuote(i.text);
    const label =
      plainText(rest || quote || "")
        .replace(/\s+/g, " ")
        .trim() || (i.attachments ?? []).map((f) => f.name).join(", ");
    if (label) out.push({ seq: i.seq, label });
  }
  return out;
}

/**
 * The question being answered at the top of the window: the last one that has
 * scrolled out above `top`. None while the next question is so close that the
 * line (`room` high) would cover it, or while nothing has scrolled out.
 */
export function questionAbove(
  rows: { seq: number; top: number; bottom: number }[],
  top: number,
  room: number,
): number | null {
  let above: number | null = null;
  for (const r of rows) {
    if (r.bottom <= top) above = r.seq;
    else return r.top < top + room ? null : above;
  }
  return above;
}

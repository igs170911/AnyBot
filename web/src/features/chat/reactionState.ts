import type { ChatItem } from "../../lib/api";

/**
 * Put an emoji on (or take it off) the answer that starts at `target`, versions
 * included. On a message of the person it is the Bot's reaction (FR-chat-18).
 */
export function reactTo(
  items: ChatItem[],
  target: number | null,
  emoji: string,
  on: boolean,
): ChatItem[] {
  if (target === null || emoji === "") return items;
  return items.map((i) => {
    if (i.kind === "user") {
      if (i.seq !== target) return i;
      const had = (i.bot_reactions ?? []).includes(emoji);
      if (on === had) return i;
      const list = i.bot_reactions ?? [];
      return {
        ...i,
        bot_reactions: on ? [...list, emoji] : list.filter((r) => r !== emoji),
      };
    }
    if (i.kind !== "bot") return i;
    const versions = reactTo(
      i.versions,
      target,
      emoji,
      on,
    ) as typeof i.versions;
    if (i.seq !== target)
      return versions === i.versions ? i : { ...i, versions };
    const has = i.reactions.includes(emoji);
    if (on === has) return { ...i, versions };
    const reactions = on
      ? [...i.reactions, emoji]
      : i.reactions.filter((r) => r !== emoji);
    return { ...i, versions, reactions };
  });
}

/**
 * The answer the 「以下為未讀」 line goes above: the first finished answer with
 * words that ended after the device's read mark. Null when everything was read.
 */
export function firstUnread(items: ChatItem[], readSeq: number): number | null {
  for (const i of items)
    if (
      i.kind === "bot" &&
      i.status !== "running" &&
      i.text !== "" &&
      i.end_seq > readSeq
    )
      return i.seq;
  return null;
}

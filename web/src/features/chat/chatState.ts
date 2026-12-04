import { t } from "../../i18n";
import type { ChatItem } from "../../lib/api";
import type { ChatState } from "./chatModel";

export { applyEvent } from "./chatEvents";
export * from "./chatModel";

/** The answer being written now: who it is and where it stands in the round. */
export function nowAnswering(state: ChatState) {
  const last = [...state.items].reverse().find((i) => i.kind === "bot");
  if (
    last?.kind !== "bot" ||
    last.status !== "running" ||
    last.speaker === null
  )
    return null;
  return { speaker: last.speaker, nth: last.nth, total: last.total };
}

export type FaceMood = "idle" | "think" | "type" | "screen" | "done" | "fail";

/** How the Bot's face looks above the input. */
export function moodOf(state: ChatState): FaceMood {
  const last = [...state.items].reverse().find((i) => i.kind === "bot");
  if (last?.kind !== "bot") return "idle";
  if (last.status === "running") {
    // the Bot is at the screen (FR-scr-14): its face shows it
    if (
      (last.steps ?? []).some(
        (s) => s.state === "running" && s.name === "computer",
      )
    )
      return "screen";
    return last.text === "" ? "think" : "type";
  }
  if (last.status === "done") return "done";
  if (last.status === "failed") return "fail";
  return "idle";
}

export function metaLine(i: Extract<ChatItem, { kind: "bot" }>): string {
  const parts: string[] = [];
  if (i.model) parts.push(i.model);
  if (i.duration_ms !== null)
    parts.push(
      t("chat.status.seconds", { n: (i.duration_ms / 1000).toFixed(1) }),
    );
  const tokens = (i.input ?? 0) + (i.output ?? 0);
  if (tokens > 0) parts.push(t("chat.status.tokens", { n: tokens }));
  return parts.join(" · ");
}

/** The item a message or reply event belongs to: the last one starting at or before `seq`. */
export function itemFor(items: ChatItem[], seq: number): ChatItem | undefined {
  let found: ChatItem | undefined;
  for (const i of items) if (i.seq <= seq) found = i;
  return found;
}

/** Whether each reply opens with its member's face and name: the first of a run by the same member. */
export function speakerTags(items: ChatItem[]): boolean[] {
  return items.map((i, at) => {
    if (i.kind !== "bot" || i.speaker === null) return false;
    const before = items[at - 1];
    return !(before?.kind === "bot" && before.speaker === i.speaker);
  });
}

/** The text of the user's last message, for the up arrow in an empty box. */
export function lastUserText(items: ChatItem[], inherited: ChatItem[]): string {
  for (const list of [items, inherited])
    for (let i = list.length - 1; i >= 0; i--) {
      const it = list[i];
      if (it?.kind === "user") return it.text;
    }
  return "";
}

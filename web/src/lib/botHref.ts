import type { Bot } from "./api";

/**
 * Where a Bot's row leads: the conversation its dot is about, so that one tap lands on the card,
 * the failure or the new reply; the last one this device had open when nothing waits.
 */
export function botHref(bot: Pick<Bot, "id" | "state">): string {
  const s = bot.state;
  return s && s.need !== "running"
    ? `#/chat/${bot.id}/${s.thread_id}`
    : `#/chat/${bot.id}`;
}

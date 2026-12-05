import { BotFace } from "../../avatar/BotFace";
import type { Bot } from "../../lib/api";

/** A schedule's Bot as a small pixel avatar; nothing when the Bot is gone. */
export function Avatar({
  bots,
  bot,
  scale = 1,
}: {
  bots: Bot[];
  bot: number | null;
  scale?: number;
}) {
  const b = bots.find((x) => x.id === bot);
  return b ? <BotFace face={b.face} scale={scale} title={b.name} /> : null;
}

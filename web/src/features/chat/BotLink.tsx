import type { ReactNode } from "react";
import { useMentionBots } from "../../lib/mentions";
import { Mention } from "../../ui/Mention";

/** 「@名字」 of the Bot with this id, opening `thread` of it; grey when the Bot was deleted. */
export function BotLink({
  id,
  name,
  thread,
  seq,
  label,
}: {
  id: number;
  name: string;
  thread: number;
  /** The message of that conversation to scroll to. */
  seq?: number;
  /** What the link says instead of the name. */
  label?: string;
}): ReactNode {
  const known = useMentionBots().find((b) => b.id === id);
  const bot = { id, name: known?.name ?? name, gone: known?.gone ?? true };
  return (
    <Mention bot={bot} thread={thread} seq={seq}>
      {label ?? `@${bot.name}`}
    </Mention>
  );
}

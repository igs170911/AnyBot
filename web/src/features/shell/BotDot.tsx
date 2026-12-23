import { type Key, useT } from "../../i18n";
import type { Bot, BotNeed } from "../../lib/api";

const DOTS: Partial<Record<BotNeed, { look: string; label: Key }>> = {
  waiting: { look: "wait", label: "shell.dot.waiting" },
  failed: { look: "failed", label: "shell.dot.failed" },
  unread: { look: "unread", label: "shell.dot.unread" },
};

/** The dot at the right of a Bot: yellow (waiting for you), red (did not get done) or blue (a new reply). None when `open` is the very conversation it is about: the person is looking at it. */
export function BotDot({ bot, open }: { bot: Bot; open?: number }) {
  const t = useT();
  const dot = bot.state && DOTS[bot.state.need];
  if (!dot || bot.state?.thread_id === open) return null;
  return (
    <span
      className={`bot-dot ${dot.look}`}
      role="img"
      aria-label={t(dot.label)}
      title={t(dot.label)}
    />
  );
}

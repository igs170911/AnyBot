import { type Key, useT } from "../../i18n";
import type { Bot, BotNeed } from "../../lib/api";
import { plainText } from "../../lib/plainText";
import { ago } from "./phoneState";

/** What a Bot is at, when that says more than its last words do. */
const AT: Partial<Record<BotNeed, { look: string; label: Key }>> = {
  waiting: { look: "wait", label: "shell.dot.waiting" },
  failed: { look: "failed", label: "shell.dot.failed" },
  running: { look: "running", label: "shell.dot.running" },
};

/** The line under the name says what the Bot is at, in its colour: a dot would say it twice. */
export const saysWhy = (bot: Bot) => Boolean(bot.state && AT[bot.state.need]);

/** The grey line under a Bot's name: what it is at, else the last thing said. */
export function BotLine({ bot, empty }: { bot: Bot; empty?: string }) {
  const t = useT();
  const at = bot.state && AT[bot.state.need];
  if (at)
    return <span className={`sub last-line at-${at.look}`}>{t(at.label)}</span>;
  const line = bot.last_line ? plainText(bot.last_line) : empty;
  return line ? <span className="sub last-line">{line}</span> : null;
}

/** When something was last said, at the right of the name. */
export function BotTime({ bot }: { bot: Bot }) {
  return bot.last_active_ms ? (
    <time className="sub bot-time">{ago(bot.last_active_ms)}</time>
  ) : null;
}

/** The right end of a Bot's row in the rail: what it is at, else how long ago it spoke. One thing, so a row is one line. */
export function BotAt({ bot }: { bot: Bot }) {
  const t = useT();
  const at = bot.state && AT[bot.state.need];
  return at ? (
    <span className={`bot-at at-${at.look}`}>{t(at.label)}</span>
  ) : (
    <BotTime bot={bot} />
  );
}

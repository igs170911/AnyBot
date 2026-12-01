import { ChevronDown, ChevronRight, Pin, PinOff } from "lucide-react";
import { useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { api, type Bot } from "../../lib/api";

const KEY = "anybot.rail.botsCollapsed";

function readCollapsed(): boolean {
  try {
    return localStorage.getItem(KEY) === "1";
  } catch {
    return false;
  }
}

function saveCollapsed(v: boolean) {
  try {
    localStorage.setItem(KEY, v ? "1" : "0");
  } catch {
    /* private window: the choice just is not remembered */
  }
}

/** Most recently active first; Bots with no message keep their own order, last. */
export function byActivity(bots: Bot[]): Bot[] {
  return [...bots].sort(
    (a, b) => (b.last_active_ms ?? 0) - (a.last_active_ms ?? 0),
  );
}

export function setPinned(bot: Bot, pinned: boolean, changed: () => void) {
  api
    .updateBot(bot.id, { pinned })
    .then(changed)
    .catch(() => {});
}

/** Bots that are not pinned: one row each, collapsible. */
export function BotList({
  bots,
  current,
  changed,
}: {
  bots: Bot[];
  current?: number;
  changed: () => void;
}) {
  const [collapsed, setCollapsed] = useState(readCollapsed);
  if (bots.length === 0) return null;
  const toggle = () => {
    saveCollapsed(!collapsed);
    setCollapsed(!collapsed);
  };
  return (
    <section className="bot-list" aria-label="Bot">
      <button
        type="button"
        className="bot-list-head"
        aria-expanded={!collapsed}
        onClick={toggle}
      >
        {collapsed ? <ChevronRight size={14} /> : <ChevronDown size={14} />}
        Bot
        <span className="sub">{bots.length}</span>
      </button>
      {!collapsed && (
        <ul>
          {byActivity(bots).map((b) => (
            <li key={b.id} className="bot-row">
              <a
                href={`#/chat/${b.id}`}
                aria-label={b.name}
                aria-current={b.id === current ? "page" : undefined}
              >
                <BotFace face={b.face} scale={2} />
                <span className="bot-row-text">
                  <span className="name">{b.name}</span>
                  {b.last_line ? (
                    <span className="sub last-line">{b.last_line}</span>
                  ) : null}
                </span>
              </a>
              <button
                type="button"
                className="pin-btn"
                aria-label={`釘選 ${b.name}`}
                title="釘選到上方"
                onClick={() => setPinned(b, true, changed)}
              >
                <Pin size={13} />
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

export function UnpinButton({
  bot,
  changed,
}: {
  bot: Bot;
  changed: () => void;
}) {
  return (
    <button
      type="button"
      className="pin-btn"
      aria-label={`取消釘選 ${bot.name}`}
      title="取消釘選"
      onClick={() => setPinned(bot, false, changed)}
    >
      <PinOff size={13} />
    </button>
  );
}

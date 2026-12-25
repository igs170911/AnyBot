import { useEffect, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { t, useT } from "../../i18n";
import { api, type Bot, type BotTemplate } from "../../lib/api";
import { introLine, pickSuggestions, templateOf } from "./suggestions";
import "./empty.css";
import { fillIn } from "../../lib/fillIn";
import { SendChips } from "../../ui/SendChips";

let cached: Promise<BotTemplate[]> | null = null;
const templates = () => {
  cached ??= api.botTemplates().catch(() => {
    cached = null;
    return [];
  });
  return cached;
};

/**
 * A chat with no messages yet: the Bot says hello and offers three things to
 * try; a click sends that text as if it were typed, or puts it in the box when it needs a word
 * from the person first (a text to work on, a subject).
 */
export function EmptyState(props: {
  bot: Bot;
  send: (text: string) => void;
  fill: (text: string, select: { from: number; to: number }) => void;
}) {
  useT();
  const { bot, send, fill } = props;
  const [list, setList] = useState<BotTemplate[]>([]);
  useEffect(() => {
    let alive = true;
    void templates().then((l) => alive && setList(l));
    return () => {
      alive = false;
    };
  }, []);
  const tries = pickSuggestions(templateOf(bot, list)).map(fillIn);
  return (
    <div className="empty-chat">
      <BotFace face={bot.face} scale={5} state="done" />
      <h2>{t("chat.hello", { name: bot.name })}</h2>
      <p className="empty-intro">{introLine(bot, list)}</p>
      <SendChips
        items={tries.map((x) => x.label)}
        send={(label) => {
          const picked = tries.find((x) => x.label === label);
          if (picked?.select) fill(picked.text, picked.select);
          else send(label);
        }}
        once={tries.every((x) => !x.select)}
      />
    </div>
  );
}

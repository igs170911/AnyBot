import { useEffect, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { t, useT } from "../../i18n";
import { api, type Bot, type BotTemplate } from "../../lib/api";
import { introLine, pickSuggestions, templateOf } from "./suggestions";
import "./empty.css";
import { RowButton } from "../../ui/RowButton";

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
 * try; a click sends that text as if it were typed.
 */
export function EmptyState(props: { bot: Bot; send: (text: string) => void }) {
  useT();
  const { bot, send } = props;
  const [list, setList] = useState<BotTemplate[]>([]);
  useEffect(() => {
    let alive = true;
    void templates().then((l) => alive && setList(l));
    return () => {
      alive = false;
    };
  }, []);
  return (
    <div className="empty-chat">
      <BotFace face={bot.face} scale={5} state="done" />
      <h2>{t("chat.hello", { name: bot.name })}</h2>
      <p className="empty-intro">{introLine(bot, list)}</p>
      <div className="empty-chips">
        {pickSuggestions(templateOf(bot, list)).map((s) => (
          <RowButton key={s} onClick={() => send(s)}>
            {s}
          </RowButton>
        ))}
      </div>
    </div>
  );
}

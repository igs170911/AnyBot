import { X } from "lucide-react";
import { type ReactNode, useEffect } from "react";
import { BotFace } from "../../avatar/BotFace";
import { useT } from "../../i18n";
import { api, type Bot } from "../../lib/api";
import { flowChatHref, setCanvasBeside } from "../../lib/flowBeside";
import { go } from "../../lib/router";
import { IconButton } from "../../ui/IconButton";

/** The chat App puts beside the canvas (flows never import the chat). */
export type ChatSlot = (bot: Bot, thread: number) => ReactNode;

/** Where 「聊天」 opens: the Bot this device opened last (else the first Bot), in its latest conversation. */
export async function openChatBeside(flow: number, bots: Bot[]) {
  const mine = bots.filter((b) => b.kind === "bot");
  const last = await api
    .getSetting("device.last_bot")
    .then((r) => r.value)
    .catch(() => null);
  const bot = mine.find((b) => b.id === last) ?? mine[0];
  if (!bot) return;
  const thread = await api.thread(bot.id);
  go(flowChatHref(flow, bot.id, thread.id));
}

/**
 * A Bot's conversation at the right of the canvas (wiki 18 FR-wf-22, ui-v9-auto-flow): its face,
 * name and 關閉 over the chat. While it is open, a message sent there says which workflow is open.
 */
export function ChatBeside({
  flow,
  bot,
  thread,
  chat,
  close,
}: {
  flow: number;
  bot: Bot;
  thread: number;
  chat: ChatSlot;
  close: () => void;
}) {
  const t = useT();
  useEffect(() => {
    setCanvasBeside(flow);
    return () => setCanvasBeside(null);
  }, [flow]);
  return (
    <aside
      className="fl-chat"
      aria-label={t("flows.chatBeside", { name: bot.name })}
    >
      <header className="fl-chat-head">
        <BotFace face={bot.face} scale={2} title={bot.name} />
        <b>{bot.name}</b>
        <IconButton icon={X} label={t("common.close")} onClick={close} />
      </header>
      <div className="fl-chat-body">{chat(bot, thread)}</div>
    </aside>
  );
}

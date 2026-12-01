import { useEffect, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { api, type Bot } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";

const RENAMES = new Set(["thread.titled", "thread.renamed"]);

/** The chat header: the thread's title after the Bot's face, the Bot's name smaller. */
export function ChatTitle({ bot, threadId }: { bot: Bot; threadId?: number }) {
  const [title, setTitle] = useState("");
  useEffect(() => {
    setTitle("");
    if (threadId === undefined) return;
    const load = () =>
      api
        .threadById(threadId)
        .then((t) => setTitle(t.title))
        .catch(() => {});
    void load();
    return onServerEvent((ev) => {
      if (ev.thread_id === threadId && RENAMES.has(ev.kind)) void load();
    });
  }, [threadId]);
  return (
    <>
      <BotFace face={bot.face} scale={2} />
      <span className="title">{title || "新對話"}</span>
      <span className="sub bot-name">{bot.name}</span>
    </>
  );
}

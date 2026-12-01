import { useEffect, useState } from "react";
import { api, type Bot } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";

/** For a group chat: every Bot, and the group's members in speaking order. A plain Bot has none. */
export function useMembers(bot: Bot): { everyone: Bot[]; members: Bot[] } {
  const [everyone, setEveryone] = useState<Bot[]>([]);
  const isGroup = bot.kind === "group";
  // Re-read when a Bot is added, renamed or re-faced.
  useEffect(() => {
    if (!isGroup) return;
    let alive = true;
    const load = () =>
      api
        .bots()
        .then((b) => alive && setEveryone(b))
        .catch(() => {});
    load();
    const off = onServerEvent((ev) => {
      if (ev.kind.startsWith("bot.")) load();
    });
    return () => {
      alive = false;
      off();
    };
  }, [isGroup]);
  const members = bot.members
    .map((id) => everyone.find((b) => b.id === id))
    .filter((b): b is Bot => b !== undefined);
  return { everyone, members };
}

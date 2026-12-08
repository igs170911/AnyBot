import { useEffect, useState } from "react";
import type { State } from "../../avatar/states";
import { onServerEvent } from "../../lib/eventStream";

/**
 * Who is answering in each chat (by chat id), and how their face looks. In a
 * single Bot's chat the speaker is the Bot itself.
 */
export type Answering = Record<number, { speaker: number; mood: State }>;

/** How long "done" shows before the face goes back to rest. */
const DONE_MS = 3000;

/** Follows the event stream: each chat's current speaker with their mood. */
export function useAnswering(): Answering {
  const [now, setNow] = useState<Answering>({});
  useEffect(() => {
    const timers = new Map<number, ReturnType<typeof setTimeout>>();
    const set = (chat: number, v: Answering[number] | null) =>
      setNow((old) => {
        const { [chat]: _gone, ...rest } = old;
        return v ? { ...rest, [chat]: v } : rest;
      });
    const off = onServerEvent((ev) => {
      const chat = ev.bot_id;
      if (chat === null) return;
      const body = (ev.body ?? {}) as Record<string, unknown>;
      const who = body.speaker;
      if (ev.kind === "turn.started") {
        clearTimeout(timers.get(chat));
        set(chat, {
          speaker: typeof who === "number" ? who : chat,
          mood: "think",
        });
      } else if (ev.kind === "text.delta") {
        setNow((old) => {
          const cur = old[chat];
          // every token lands here: change nothing once it is already typing
          return cur && cur.mood !== "type"
            ? { ...old, [chat]: { ...cur, mood: "type" } }
            : old;
        });
      } else if (ev.kind === "turn.ended") {
        setNow((old) => {
          const cur = old[chat];
          return cur ? { ...old, [chat]: { ...cur, mood: "done" } } : old;
        });
        timers.set(
          chat,
          setTimeout(() => set(chat, null), DONE_MS),
        );
      } else if (ev.kind === "chat.notice") set(chat, null);
    });
    return () => {
      off();
      for (const t of timers.values()) clearTimeout(t);
    };
  }, []);
  return now;
}

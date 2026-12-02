import { useEffect, useState } from "react";
import { api, type Bot, type ChatThread } from "../../lib/api";
import type { Item } from "./items";
import { whenLabel } from "./match";

const WAIT_MS = 200;
const RECENT_THREADS = 5;
const SEARCH_MAX = 6;

type Open = (bot: number, thread: number) => void;

function threadItem(
  t: { id: number; bot_id: number; title: string; updated_ms?: number },
  bots: Bot[],
  open: Open,
): Item {
  const who = bots.find((b) => b.id === t.bot_id)?.name ?? "";
  const when = t.updated_ms ? whenLabel(t.updated_ms) : "";
  return {
    key: `thread${t.id}`,
    group: "thread",
    label: t.title || "新對話",
    right: [who, when].filter(Boolean).join(" · "),
    run: () => open(t.bot_id, t.id),
  };
}

/** The Bots, and the conversations: recent ones when `query` is empty, else title matches across all Bots. */
export function usePaletteData(open: boolean, query: string, go: Open) {
  const [bots, setBots] = useState<Bot[]>([]);
  // Tagged with the query they answer, so a slow answer never shows under a newer query.
  const [found, setFound] = useState<{ q: string; items: Item[] }>({
    q: "",
    items: [],
  });

  useEffect(() => {
    if (!open) return;
    let alive = true;
    api
      .bots()
      .then((b) => alive && setBots(b))
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [open]);

  const text = query.trim();
  useEffect(() => {
    if (!open) return;
    let alive = true;
    const find = async () => {
      let list: ChatThread[] = [];
      if (text === "") {
        const recent = [...bots]
          .filter((b) => !b.deleted && b.last_active_ms)
          .sort((a, b) => (b.last_active_ms ?? 0) - (a.last_active_ms ?? 0))
          .slice(0, 3);
        const pages = await Promise.all(
          recent.map((b) =>
            api.threads(b.id, false, null, 2).then((p) => p.threads),
          ),
        );
        list = pages
          .flat()
          .sort((a, b) => b.updated_ms - a.updated_ms)
          .slice(0, RECENT_THREADS);
      } else {
        const hits = (await api.search(text)).filter((h) => h.kind === "title");
        const ids = [...new Set(hits.map((h) => h.thread_id))].slice(
          0,
          SEARCH_MAX,
        );
        const got = await Promise.all(
          ids.map((id) => api.threadById(id).catch(() => null)),
        );
        list = got.filter((t): t is ChatThread => t !== null);
      }
      if (alive)
        setFound({ q: text, items: list.map((t) => threadItem(t, bots, go)) });
    };
    const timer = window.setTimeout(
      () => void find().catch(() => alive && setFound({ q: text, items: [] })),
      text === "" ? 0 : WAIT_MS,
    );
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [open, text, bots, go]);

  return { bots, threads: found.q === text ? found.items : [] };
}

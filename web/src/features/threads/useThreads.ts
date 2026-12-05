import { useCallback, useEffect, useRef, useState } from "react";
import { t } from "../../i18n";
import { api, type ChatThread } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";

const PAGE = 30;
const SETTLE_MS = 250;

/** Events that change what the list shows. */
const CHANGES = new Set([
  "chat.user",
  "turn.started",
  "turn.ended",
  "gate.asked",
  "gate.answered",
  "loop.paused",
  "loop.resolved",
  "text.done",
  "thread.titled",
  "thread.renamed",
  "thread.archived",
  "thread.restored",
  "thread.deleted",
  "thread.forked",
]);

/**
 * A Bot's threads (or its archived ones), paged, refreshed as events arrive.
 * `scheduled` keeps the threads of scheduled workflows apart (wiki 17 FR-sch-5).
 */
export function useThreads(
  botId: number | undefined,
  archived: boolean,
  scheduled?: boolean,
) {
  const [threads, setThreads] = useState<ChatThread[]>([]);
  const [next, setNext] = useState<string | null>(null);
  const [error, setError] = useState("");
  const count = useRef(0);
  const loading = useRef(false);

  const refresh = useCallback(async () => {
    if (botId === undefined) return;
    try {
      const r = await api.threads(
        botId,
        archived,
        null,
        Math.max(PAGE, count.current),
        scheduled,
      );
      count.current = r.threads.length;
      setThreads(r.threads);
      setNext(r.next_before);
      setError("");
    } catch (e) {
      setError(e instanceof Error ? e.message : t("threads.loadFailed"));
    }
  }, [botId, archived, scheduled]);

  useEffect(() => {
    count.current = 0;
    setThreads([]);
    setNext(null);
    void refresh();
  }, [refresh]);

  useEffect(() => {
    let timer: number | undefined;
    const off = onServerEvent((ev) => {
      if (ev.thread_id === null || !CHANGES.has(ev.kind)) return;
      window.clearTimeout(timer);
      timer = window.setTimeout(() => void refresh(), SETTLE_MS);
    });
    return () => {
      off();
      window.clearTimeout(timer);
    };
  }, [refresh]);

  const more = useCallback(async () => {
    if (botId === undefined || next === null || loading.current) return;
    loading.current = true;
    try {
      const r = await api.threads(botId, archived, next, PAGE, scheduled);
      setThreads((old) => {
        const have = new Set(old.map((t) => t.id));
        return [...old, ...r.threads.filter((t) => !have.has(t.id))];
      });
      count.current += r.threads.length;
      setNext(r.next_before);
    } catch {
      /* the next scroll tries again */
    } finally {
      loading.current = false;
    }
  }, [botId, archived, scheduled, next]);

  return { threads, hasMore: next !== null, more, refresh, error };
}

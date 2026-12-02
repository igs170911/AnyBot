import { useEffect, useMemo, useRef, useState } from "react";
import { useT } from "../../i18n";
import { activityApi, type Task } from "../../lib/activityApi";
import { rangeOf } from "../../lib/activityState";
import type { Bot } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import { useInfinite } from "../../lib/useInfinite";
import { NO_FILTERS, TaskFilters } from "./TaskFilters";
import { TaskRow } from "./TaskRow";

/** Events that change a task's row. */
const TASK_EVENTS = /^(chat\.user|turn\.|gate\.|loop\.|tool\.finished)/;

/** Every Bot's tasks, waiting first, then running, then newest; it keeps loading as you scroll. */
export function TaskList({ bots }: { bots: Bot[] }) {
  const t = useT();
  const [filters, setFilters] = useState(NO_FILTERS);
  const [open, setOpen] = useState<number | null>(null);
  const [now, setNow] = useState(() => Date.now());
  const key = JSON.stringify(filters);
  const list = useInfinite<Task, string>(key, async (after) => {
    const r =
      filters.range === "all" ? null : rangeOf(filters.range, Date.now());
    const page = await activityApi.tasks({
      bot: filters.bot ?? undefined,
      status: filters.status,
      from: r?.from,
      q: filters.q.trim() || undefined,
      after,
    });
    setNow(Date.now());
    return { items: page.tasks, next: page.next };
  });
  // a task changes while you look: fetch the list again, not on every event
  const reload = useRef(list.reload);
  reload.current = list.reload;
  useEffect(() => {
    let timer = 0;
    const off = onServerEvent((e) => {
      if (!TASK_EVENTS.test(e.kind)) return;
      window.clearTimeout(timer);
      timer = window.setTimeout(() => reload.current(), 600);
    });
    return () => {
      off();
      window.clearTimeout(timer);
    };
  }, []);
  const byId = useMemo(() => new Map(bots.map((b) => [b.id, b])), [bots]);
  return (
    <>
      <TaskFilters bots={bots} value={filters} onChange={setFilters} />
      {list.items.length === 0 && list.done ? (
        <p className="pg-note">
          {key === JSON.stringify(NO_FILTERS)
            ? t("tasks.empty")
            : t("tasks.emptyFiltered")}
        </p>
      ) : (
        <ul className="tk-list" aria-label={t("tasks.title")}>
          {list.items.map((task) => (
            <TaskRow
              key={task.id}
              task={task}
              bot={byId.get(task.bot_id)}
              open={open === task.id}
              now={now}
              onToggle={() => setOpen(open === task.id ? null : task.id)}
            />
          ))}
        </ul>
      )}
      {list.failed ? (
        <p className="pg-note">
          {t("tasks.loadFailed")}{" "}
          <button type="button" className="btn sm" onClick={list.reload}>
            {t("tasks.retry")}
          </button>
        </p>
      ) : null}
      {list.loading ? <p className="pg-note">{t("tasks.loading")}</p> : null}
      <div className="pg-end" ref={list.sentinel} />
    </>
  );
}

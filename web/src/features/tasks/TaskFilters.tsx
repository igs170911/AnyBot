import { Download } from "lucide-react";
import { useT } from "../../i18n";
import { queryString, type TaskQuery } from "../../lib/activityApi";
import { rangeOf } from "../../lib/activityState";
import type { Bot } from "../../lib/api";

export type RangeKind = "all" | "today" | "week" | "month";
export type Filters = {
  bot: number | null;
  status: string;
  range: RangeKind;
  q: string;
};

export const NO_FILTERS: Filters = {
  bot: null,
  status: "all",
  range: "all",
  q: "",
};

/** What the server is asked for the filters as set (the list and the export use the same). */
export function filterQuery(f: Filters, now: number): TaskQuery {
  const r = f.range === "all" ? null : rangeOf(f.range, now);
  return {
    bot: f.bot ?? undefined,
    status: f.status,
    from: r?.from,
    q: f.q.trim() || undefined,
  };
}

/** The link that downloads the tasks these filters show, as JSON. */
export function exportHref(f: Filters, now = Date.now()): string {
  return `/api/tasks/export${queryString({ ...filterQuery(f, now) })}`;
}

const STATUSES = [
  "running",
  "waiting",
  "done",
  "failed",
  "stopped",
  "interrupted",
];

/** Bot, status, date and a word to search for. */
export function TaskFilters({
  bots,
  value,
  onChange,
}: {
  bots: Bot[];
  value: Filters;
  onChange: (f: Filters) => void;
}) {
  const t = useT();
  const set = (patch: Partial<Filters>) => onChange({ ...value, ...patch });
  return (
    <search className="pg-filters">
      <select
        className="pg-field"
        aria-label={t("tasks.filter.bot")}
        value={value.bot ?? ""}
        onChange={(e) =>
          set({ bot: e.target.value ? Number(e.target.value) : null })
        }
      >
        <option value="">{t("tasks.filter.allBots")}</option>
        {bots
          .filter((b) => b.kind === "bot")
          .map((b) => (
            <option key={b.id} value={b.id}>
              {b.name}
            </option>
          ))}
      </select>
      <select
        className="pg-field"
        aria-label={t("tasks.filter.status")}
        value={value.status}
        onChange={(e) => set({ status: e.target.value })}
      >
        <option value="all">{t("tasks.filter.allStatus")}</option>
        {STATUSES.map((s) => (
          <option key={s} value={s}>
            {t(`tasks.status.${s}` as "tasks.status.done")}
          </option>
        ))}
      </select>
      <select
        className="pg-field"
        aria-label={t("tasks.filter.date")}
        value={value.range}
        onChange={(e) => set({ range: e.target.value as RangeKind })}
      >
        <option value="all">{t("tasks.filter.anyDate")}</option>
        <option value="today">{t("tasks.filter.today")}</option>
        <option value="week">{t("tasks.filter.week")}</option>
        <option value="month">{t("tasks.filter.month")}</option>
      </select>
      <input
        type="search"
        className="pg-field pg-search"
        aria-label={t("tasks.filter.search")}
        placeholder={t("tasks.filter.search")}
        value={value.q}
        onChange={(e) => set({ q: e.target.value })}
      />
      <a
        className="btn sm"
        href={exportHref(value)}
        download="anybot-activity.json"
        aria-label={t("tasks.filter.export")}
        title={t("tasks.filter.export")}
      >
        <Download size={14} aria-hidden="true" />
      </a>
    </search>
  );
}

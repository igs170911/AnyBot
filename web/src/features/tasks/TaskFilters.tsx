import { Download } from "lucide-react";
import { useT } from "../../i18n";
import { queryString, type TaskQuery } from "../../lib/activityApi";
import { rangeOf } from "../../lib/activityState";
import type { Bot } from "../../lib/api";
import { FilterBar } from "../../ui/FilterBar";
import { SearchField } from "../../ui/SearchField";
import { Select } from "../../ui/Select";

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
    <FilterBar
      selects={
        <>
          <Select
            label={t("tasks.filter.bot")}
            value={value.bot === null ? "" : String(value.bot)}
            onChange={(v) => set({ bot: v ? Number(v) : null })}
            options={[
              { value: "", label: t("tasks.filter.allBots") },
              ...bots
                .filter((b) => b.kind === "bot")
                .map((b) => ({ value: String(b.id), label: b.name })),
            ]}
          />
          <Select
            label={t("tasks.filter.status")}
            value={value.status}
            onChange={(status) => set({ status })}
            options={[
              { value: "all", label: t("tasks.filter.allStatus") },
              ...STATUSES.map((s) => ({
                value: s,
                label: t(`tasks.status.${s}` as "tasks.status.done"),
              })),
            ]}
          />
          <Select<RangeKind>
            label={t("tasks.filter.date")}
            value={value.range}
            onChange={(range) => set({ range })}
            options={[
              { value: "all", label: t("tasks.filter.anyDate") },
              { value: "today", label: t("tasks.filter.today") },
              { value: "week", label: t("tasks.filter.week") },
              { value: "month", label: t("tasks.filter.month") },
            ]}
          />
        </>
      }
      search={
        <SearchField
          label={t("tasks.filter.search")}
          value={value.q}
          onChange={(q) => set({ q })}
        />
      }
      tools={
        <a
          className="icon-btn"
          href={exportHref(value)}
          download="anybot-activity.json"
          aria-label={t("tasks.filter.export")}
          title={t("tasks.filter.export")}
        >
          <Download size={16} aria-hidden="true" />
        </a>
      }
    />
  );
}

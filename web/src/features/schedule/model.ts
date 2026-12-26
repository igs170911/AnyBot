import type { Key } from "../../i18n";
import type { Bot } from "../../lib/api";
import type { Calendar, CalendarRun, Schedule } from "../../lib/api/schedule";
import type { EventKind } from "../../ui/EventChip";
import { addDays } from "./dates";

type T = (key: Key, params?: Record<string, string | number>) => string;

/** One entry of the calendar: a run or a time to come. */
export type Entry = {
  key: string;
  at: number;
  flowId: number;
  name: string;
  bot: number | null;
  kind: EventKind;
  tags: string[];
  run?: CalendarRun;
  schedule?: Schedule;
};

function runKind(r: CalendarRun): EventKind {
  switch (r.state) {
    case "waiting":
      return "running";
    case "queued":
    case "running":
    case "done":
    case "failed":
    case "stopped":
    case "interrupted":
      return r.state;
  }
}

/** The small words of a run: 手動, Bot 叫的, 沒有變化, 沒驗證 (FR-sch-12, 16, 17). */
function runTags(r: CalendarRun, t: T): string[] {
  const tags: string[] = [];
  if (r.by === "manual") tags.push(t("schedule.tag.manual"));
  else if (r.by.startsWith("bot:")) tags.push(t("schedule.tag.bot"));
  if (r.unchanged) tags.push(t("schedule.tag.unchanged"));
  if (r.unverified) tags.push(t("schedule.tag.unverified"));
  return tags;
}

/** Every entry of a calendar answer, oldest first (FR-sch-14, 15). */
export function entries(cal: Calendar, t: T): Entry[] {
  const of = new Map(cal.schedules.map((s) => [s.id, s]));
  const out: Entry[] = [];
  const base = (id: number) => {
    const s = of.get(id);
    return {
      flowId: id,
      name: s?.name ?? "",
      bot: s?.bot ?? null,
      schedule: s,
    };
  };
  for (const r of cal.runs)
    out.push({
      key: `r${r.id}`,
      at: r.at_ms,
      ...base(r.flow_id),
      kind: runKind(r),
      tags: runTags(r, t),
      run: r,
    });
  for (const s of cal.schedules)
    for (const at of s.planned)
      out.push({
        key: `p${s.id}-${at}`,
        at,
        ...base(s.id),
        kind: s.paused ? "paused" : "planned",
        tags: [],
      });
  for (const s of cal.schedules)
    for (const d of s.planned_days)
      out.push({
        key: `d${s.id}-${d.at_ms}`,
        at: d.at_ms,
        ...base(s.id),
        kind: s.paused ? "paused" : "planned",
        tags: [t("schedule.tag.count", { n: d.count })],
      });
  return out.sort((a, b) => a.at - b.at || a.key.localeCompare(b.key));
}

/** What the calendar shows with a Bot picked in the filter. */
export type Shown = {
  /** The Bots to pick from: those with a schedule. Empty when there is nothing to tell apart. */
  choices: Bot[];
  /** The Bot in effect: null (every Bot) once the picked one has no schedule left. */
  only: number | null;
  cal: Calendar;
};

/** The calendar with only the schedules `picked` takes part in, and their runs. */
export function shownFor(
  cal: Calendar,
  bots: Bot[],
  picked: number | null,
): Shown {
  const used = new Set(cal.schedules.flatMap((s) => s.bots));
  const found = bots.filter((b) => used.has(b.id));
  const choices = found.length > 1 ? found : [];
  const only = choices.some((b) => b.id === picked) ? picked : null;
  if (only === null) return { choices, only, cal };
  const schedules = cal.schedules.filter((s) => s.bots.includes(only));
  const ids = new Set(schedules.map((s) => s.id));
  const runs = cal.runs.filter((r) => ids.has(r.flow_id));
  return { choices, only, cal: { ...cal, schedules, runs } };
}

/** The entries of the day starting at `day`. */
export function ofDay(list: Entry[], day: number): Entry[] {
  const end = addDays(day, 1);
  return list.filter((e) => e.at >= day && e.at < end);
}

/** The two-hour bands of a week or day grid: from 07:00 to 19:00 at least, wider when needed. */
export function bands(list: Entry[]): number[] {
  const hours = list.map((e) => new Date(e.at).getHours());
  const start = Math.min(7, ...hours);
  const last = Math.max(19, ...hours);
  const out: number[] = [];
  for (let h = start; h <= last; h += 2) out.push(h);
  return out;
}

/** The band of the grid an entry falls in. */
export function bandOf(at: number, list: number[]): number {
  const h = new Date(at).getHours();
  let found = list[0];
  for (const b of list) if (h >= b) found = b;
  return found;
}

/** Each schedule's next time within 14 days, paused ones left out, at most 6 (FR-sch-16). */
export function upcoming(cal: Calendar, now: number): Schedule[] {
  const end = now + 14 * 24 * 3_600_000;
  return cal.schedules
    .filter(
      (s) =>
        !s.paused && s.next_ms !== null && s.next_ms >= now && s.next_ms <= end,
    )
    .sort((a, b) => (a.next_ms ?? 0) - (b.next_ms ?? 0))
    .slice(0, 6);
}

/** No schedule at all, and nothing ran in this stretch either. */
export const nothingYet = (cal: Calendar): boolean =>
  cal.schedules.length === 0 && cal.runs.length === 0;

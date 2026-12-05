import type { Key } from "../../i18n";
import type {
  Calendar,
  CalendarRun,
  Rule,
  Schedule,
} from "../../lib/api/schedule";
import type { EventKind } from "../../ui/EventChip";
import { addDays, clock, dayOf, dayStart } from "./dates";

type T = (key: Key, params?: Record<string, string | number>) => string;

/** One entry of the calendar: a run, a missed time, or a time to come. */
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

/** The small words of a run: 手動, 補跑, Bot 叫的, 沒有變化, 沒驗證 (FR-sch-8, 12, 16, 17). */
function runTags(r: CalendarRun, t: T): string[] {
  const tags: string[] = [];
  if (r.by === "manual") tags.push(t("schedule.tag.manual"));
  else if (r.by === "catchup") tags.push(t("schedule.tag.catchup"));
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
  for (const m of cal.missed)
    for (const at of m.times)
      out.push({
        key: `m${m.flow_id}-${at}`,
        at,
        ...base(m.flow_id),
        kind: "missed",
        tags: [],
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
  return out.sort((a, b) => a.at - b.at || a.key.localeCompare(b.key));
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

/** 「今天 13:00」「明天 07:30」「週四 09:00」「12/30 09:00」. */
export function whenText(at: number, now: number, t: T): string {
  const time = clock(at);
  const days = Math.round((dayStart(at) - dayStart(now)) / 86_400_000);
  if (days === 0) return t("schedule.when.today", { time });
  if (days === 1) return t("schedule.when.tomorrow", { time });
  if (days > 1 && days < 7)
    return t("schedule.when.week", { w: t(`schedule.wd.${dayOf(at)}`), time });
  const d = new Date(at);
  return t("schedule.when.date", { m: d.getMonth() + 1, d: d.getDate(), time });
}

const WORKDAYS = "mo,tu,we,th,fr";

/** How a rule repeats, in words: 「每天」「每週一、四」「每月 31 號」… */
export function repeatText(r: Rule, t: T): string {
  const n = r.every ?? 1;
  const wd = (d: string) => t(`schedule.wd.${d}` as Key);
  switch (r.freq) {
    case "once": {
      const [, m, d] = (r.date ?? "").split("-").map(Number);
      return t("schedule.repeat.once", { m, d });
    }
    case "minutes":
      return t("schedule.repeat.minutes", { n });
    case "hours":
      return n === 1
        ? t("schedule.repeat.hour")
        : t("schedule.repeat.hours", { n });
    case "days":
      return n === 1
        ? t("schedule.repeat.day")
        : t("schedule.repeat.days", { n });
    case "weeks": {
      const days = r.days ?? [];
      if (n === 1 && days.join(",") === WORKDAYS)
        return t("schedule.repeat.workdays");
      const list = days.map(wd).join(t("schedule.repeat.join"));
      return n === 1
        ? t("schedule.repeat.week", { days: list })
        : t("schedule.repeat.weeks", { n, days: list });
    }
    case "months":
      if (n !== 1) return t("schedule.repeat.months", { n });
      if (r.nth)
        return r.nth.week < 0
          ? t("schedule.repeat.monthLast", { w: wd(r.nth.day) })
          : t("schedule.repeat.monthNth", { k: r.nth.week, w: wd(r.nth.day) });
      return t("schedule.repeat.monthDay", { day: r.day ?? 1 });
    case "years":
      return t("schedule.repeat.year", { m: r.month ?? 1, d: r.day ?? 1 });
  }
}

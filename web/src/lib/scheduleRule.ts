import type { Key, useT } from "../i18n";
import { DAYS, type Day, type Rule } from "./api/schedule";

/**
 * The 「什麼時候」 of a schedule (wiki 17 FR-sch-2) as a form holds it, the
 * time rule it stands for and back, and how rules and times read in words;
 * shared by the 「＋ 排程」 form and the canvas's 定時 trigger.
 */

type T = ReturnType<typeof useT>;

/** Local midnight of the day `ms` falls on. */
export function dayStart(ms: number): number {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

/** The weekday of `ms`. */
export function dayOf(ms: number): Day {
  return DAYS[(new Date(ms).getDay() + 6) % 7];
}

export const pad = (n: number) => String(n).padStart(2, "0");

/** `HH:MM` of `ms`. */
export function clock(ms: number): string {
  const d = new Date(ms);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** `YYYY-MM-DD` of `ms`. */
export function isoDay(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export type Basic = "once" | "days" | "weeks" | "months";
export type Adv =
  | "none"
  | "minutes"
  | "hours"
  | "days"
  | "workdays"
  | "weeks"
  | "years";

/** What the form holds of when a schedule runs. */
export type RuleForm = {
  basic: Basic;
  /** A frequency from 「進階」; wins over `basic` when set. */
  adv: Adv;
  every: number;
  time: string;
  date: string;
  days: Day[];
  monthDay: number;
  month: number;
  /** Monthly on a day number or on the nth weekday (「進階」). */
  monthBy: "day" | "nth";
  /** 1 to 4, or -1 for the last. */
  nthWeek: number;
  nthDay: Day;
};

const WORKDAYS: Day[] = ["mo", "tu", "we", "th", "fr"];

/** A new 「什麼時候」: weekly on today's weekday at 09:00 (the drawing in wiki 19). */
export function newRuleForm(now: number): RuleForm {
  const d = new Date(now);
  return {
    basic: "weeks",
    adv: "none",
    every: 1,
    time: "09:00",
    date: isoDay(now),
    days: [dayOf(now)],
    monthDay: d.getDate(),
    month: d.getMonth() + 1,
    monthBy: "day",
    nthWeek: 1,
    nthDay: dayOf(now),
  };
}

/** Which inputs the form shows for what is picked. */
export function fieldsOf(f: RuleForm): {
  date: boolean;
  days: boolean;
  monthDay: boolean;
  monthNth: boolean;
  month: boolean;
  every: boolean;
  time: boolean;
} {
  const k = f.adv === "none" ? f.basic : f.adv;
  return {
    date: k === "once",
    days: k === "weeks",
    monthDay: k === "years" || (k === "months" && f.monthBy === "day"),
    monthNth: k === "months" && f.monthBy === "nth",
    month: k === "years",
    every: f.adv !== "none" && f.adv !== "workdays" && f.adv !== "years",
    time: k !== "minutes",
  };
}

/** The time rule the form stands for (wiki 17 FR-sch-2). */
export function ruleOf(f: RuleForm): Rule {
  const time = f.time;
  switch (f.adv) {
    case "minutes":
      return { freq: "minutes", every: f.every };
    case "hours":
      return { freq: "hours", every: f.every, time };
    case "days":
      return { freq: "days", every: f.every, time };
    case "workdays":
      return { freq: "weeks", days: WORKDAYS, time };
    case "weeks":
      return { freq: "weeks", every: f.every, days: f.days, time };
    case "years":
      return { freq: "years", month: f.month, day: f.monthDay, time };
    case "none":
      break;
  }
  switch (f.basic) {
    case "once":
      return { freq: "once", date: f.date, time };
    case "days":
      return { freq: "days", time };
    case "weeks":
      return { freq: "weeks", days: f.days, time };
    case "months": {
      const every = f.every > 1 ? { every: f.every } : {};
      if (f.monthBy === "nth")
        return {
          freq: "months",
          ...every,
          nth: { week: f.nthWeek, day: f.nthDay },
          time,
        };
      return { freq: "months", ...every, day: f.monthDay, time };
    }
  }
}

/** A rule as the form shows it, to edit it again (the canvas's 定時 card). */
export function formOf(r: Rule, now: number): RuleForm {
  const f = {
    ...newRuleForm(now),
    time: r.time ?? "09:00",
    every: r.every ?? 1,
  };
  const many = (r.every ?? 1) > 1;
  switch (r.freq) {
    case "once":
      return { ...f, basic: "once", date: r.date ?? f.date };
    case "minutes":
    case "hours":
      return { ...f, adv: r.freq };
    case "days":
      return many ? { ...f, adv: "days" } : { ...f, basic: "days" };
    case "weeks": {
      const days = r.days ?? [];
      if (!many && days.join(",") === WORKDAYS.join(","))
        return { ...f, adv: "workdays" };
      return {
        ...f,
        days,
        ...(many ? { adv: "weeks" as const } : { basic: "weeks" as const }),
      };
    }
    case "months":
      return {
        ...f,
        basic: "months",
        monthDay: r.day ?? f.monthDay,
        ...(r.nth
          ? { monthBy: "nth" as const, nthWeek: r.nth.week, nthDay: r.nth.day }
          : {}),
      };
    case "years":
      return {
        ...f,
        adv: "years",
        month: r.month ?? f.month,
        monthDay: r.day ?? f.monthDay,
      };
  }
}

/** 「12/17（四）09:00」: a next time as the form shows it. */
export function nextText(ms: number, t: T): string {
  const d = new Date(ms);
  return t("schedule.form.nextDate", {
    m: d.getMonth() + 1,
    d: d.getDate(),
    w: t(`schedule.wd.${dayOf(ms)}`),
    time: clock(ms),
  });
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
      if (n === 1 && days.join(",") === WORKDAYS.join(","))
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

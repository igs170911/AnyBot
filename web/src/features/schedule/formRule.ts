import type { Graph } from "../../lib/api/flows";
import type { Day, MissedChoice, Rule } from "../../lib/api/schedule";
import { dayOf, isoDay } from "./dates";

export type Basic = "once" | "days" | "weeks" | "months";
export type Adv =
  | "none"
  | "minutes"
  | "hours"
  | "days"
  | "workdays"
  | "weeks"
  | "years";

/** What the 「＋ 排程」 form holds. */
export type Form = {
  bot: string;
  basic: Basic;
  /** A frequency from 「進階」; wins over `basic` when set. */
  adv: Adv;
  every: number;
  time: string;
  date: string;
  days: Day[];
  monthDay: number;
  month: number;
  task: string;
  missed: MissedChoice;
};

const WORKDAYS: Day[] = ["mo", "tu", "we", "th", "fr"];

/** A new form: weekly on today's weekday at 09:00 (the drawing in wiki 19). */
export function newForm(now: number, bot = "", task = ""): Form {
  const d = new Date(now);
  return {
    bot,
    basic: "weeks",
    adv: "none",
    every: 1,
    time: "09:00",
    date: isoDay(now),
    days: [dayOf(now)],
    monthDay: d.getDate(),
    month: d.getMonth() + 1,
    task,
    missed: "once",
  };
}

/** Which inputs the form shows for what is picked. */
export function fieldsOf(f: Form): {
  date: boolean;
  days: boolean;
  monthDay: boolean;
  month: boolean;
  every: boolean;
  time: boolean;
} {
  const k = f.adv === "none" ? f.basic : f.adv;
  return {
    date: k === "once",
    days: k === "weeks",
    monthDay: k === "months" || k === "years",
    month: k === "years",
    every: f.adv !== "none" && f.adv !== "workdays" && f.adv !== "years",
    time: k !== "minutes",
  };
}

/** The time rule the form stands for (wiki 17 FR-sch-2). */
export function ruleOf(f: Form): Rule {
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
    case "months":
      return { freq: "months", day: f.monthDay, time };
  }
}

/** A schedule's name: the first line of what it does, at most 20 characters. */
export function nameOf(task: string): string {
  const line = task.trim().split("\n")[0].trim();
  return [...line].slice(0, 20).join("");
}

/** The two-card workflow a schedule is (FR-sch-1): a timed trigger, then the Bot's task. */
export function graphOf(f: Form): Graph {
  return {
    nodes: [
      {
        id: 1,
        x: 0,
        y: 0,
        type: "trigger",
        on: "schedule",
        rule: ruleOf(f),
        missed: f.missed,
      },
      {
        id: 2,
        x: 320,
        y: 0,
        type: "bot",
        bot: Number(f.bot),
        task: f.task.trim(),
        files: false,
      },
    ],
    edges: [{ from: 1, to: 2 }],
    notes: [],
  };
}

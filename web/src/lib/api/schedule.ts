import { request } from "../request";
import type { RunState } from "./flowRuns";

/** A weekday; weeks start on Monday. */
export type Day = "mo" | "tu" | "we" | "th" | "fr" | "sa" | "su";

export const DAYS: Day[] = ["mo", "tu", "we", "th", "fr", "sa", "su"];

export type Freq =
  | "once"
  | "minutes"
  | "hours"
  | "days"
  | "weeks"
  | "months"
  | "years";

/** When a scheduled workflow runs (wiki 17 FR-sch-2); the shape of `anybot_flows::Rule`. */
export type Rule = {
  freq: Freq;
  every?: number;
  /** `HH:MM`. */
  time?: string;
  /** `YYYY-MM-DD`, for once. */
  date?: string;
  days?: Day[];
  day?: number;
  nth?: { week: number; day: Day };
  month?: number;
};

/** One scheduled workflow and the times it comes round in the stretch asked for. */
export type Schedule = {
  id: number;
  name: string;
  /** The first Bot card's Bot: whose avatar the calendar shows. */
  bot: number | null;
  /** Every Bot that has a card in it, the first one first: what the calendar filters by. */
  bots: number[];
  task: string;
  rule: Rule;
  next_ms: number | null;
  paused: boolean;
  /** Why it was paused (`@i18n:` text), empty when the person paused it. */
  paused_why: string;
  last_ms: number | null;
  planned: number[];
  /** A schedule that comes round too often to list: one line per day, with the first time of it and how many. */
  planned_days: { at_ms: number; count: number }[];
};

/** A run on the calendar; `by` is schedule, manual, bot:<id>… */
export type CalendarRun = {
  id: number;
  flow_id: number;
  by: string;
  state: RunState;
  why: string | null;
  unchanged: boolean;
  /** A Bot changed something and never checked it (FR-sch-16). */
  unverified?: boolean;
  at_ms: number;
  ended_ms: number | null;
  thread_id: number | null;
};

export type Calendar = {
  now_ms: number;
  schedules: Schedule[];
  runs: CalendarRun[];
};

export type ScheduleState = {
  next_ms: number | null;
  paused: boolean;
  paused_why: string;
  last_ms: number | null;
};

/** `/api/schedule` and a scheduled workflow's timer (wiki 17). */
export const scheduleApi = {
  calendar: (from: number, to: number) =>
    request<Calendar>("GET", `/schedule?from=${from}&to=${to}`),
  /** When `rule` would run next; a wrong rule rejects with its code. */
  next: (rule: Rule) =>
    request<{ next_ms: number }>("POST", "/schedule/next", { rule }).then(
      (r) => r.next_ms,
    ),
  pause: (flow: number) =>
    request<{ schedule: ScheduleState }>("POST", `/flows/${flow}/pause`, {}),
  resume: (flow: number) =>
    request<{ schedule: ScheduleState }>("POST", `/flows/${flow}/resume`, {}),
};

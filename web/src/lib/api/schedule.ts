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

/** What happens to times missed while AnyBot was off (FR-sch-8). */
export type MissedChoice = "once" | "skip";

/** One scheduled workflow and the times it comes round in the stretch asked for. */
export type Schedule = {
  id: number;
  name: string;
  /** The first Bot card's Bot: whose avatar the calendar shows. */
  bot: number | null;
  task: string;
  rule: Rule;
  missed: MissedChoice;
  next_ms: number | null;
  paused: boolean;
  /** Why it was paused (`@i18n:` text), empty when the person paused it. */
  paused_why: string;
  last_ms: number | null;
  planned: number[];
  /** Times past the ones listed in `planned`. */
  planned_more: number;
};

/** A run on the calendar; `by` is schedule, catchup, manual, bot:<id>… */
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
  missed: { flow_id: number; times: number[] }[];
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

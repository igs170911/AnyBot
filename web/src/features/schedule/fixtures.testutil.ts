import type { Schedule } from "../../lib/api/schedule";

const H = 3_600_000;
/** Tuesday 2026-12-15 10:00, local time. */
export const NOW = new Date(2026, 11, 15, 10, 0).getTime();

/** A daily schedule of Bot 2, next tomorrow 07:00. */
export function sched(over: Partial<Schedule> = {}): Schedule {
  return {
    id: 1,
    name: "brief",
    bot: 2,
    task: "news",
    rule: { freq: "days", time: "07:30" },
    missed: "once",
    next_ms: NOW + 21 * H,
    paused: false,
    paused_why: "",
    last_ms: null,
    planned: [],
    planned_more: 0,
    ...over,
  };
}

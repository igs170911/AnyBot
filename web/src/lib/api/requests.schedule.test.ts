import { runCases } from "./cases.testutil";
import { scheduleApi } from "./schedule";

const cal = { now_ms: 1, schedules: [], runs: [], missed: [] };
const st = { next_ms: 5, paused: true, paused_why: "", last_ms: null };

runCases("schedule_requests", [
  {
    name: "calendar",
    call: () => scheduleApi.calendar(10, 20),
    route: "GET /schedule",
    search: "?from=10&to=20",
    reply: cal,
  },
  {
    name: "next",
    call: () => scheduleApi.next({ freq: "days", time: "09:00" }),
    route: "POST /schedule/next",
    body: { rule: { freq: "days", time: "09:00" } },
    reply: { next_ms: 42 },
    result: 42,
  },
  {
    name: "pause",
    call: () => scheduleApi.pause(3),
    route: "POST /flows/:id/pause",
    body: {},
    reply: { schedule: st },
  },
  {
    name: "resume",
    call: () => scheduleApi.resume(3),
    route: "POST /flows/:id/resume",
    body: {},
    reply: { schedule: st },
  },
]);

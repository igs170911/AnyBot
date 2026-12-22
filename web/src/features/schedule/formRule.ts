import type { Graph } from "../../lib/api/flows";
import type { Schedule } from "../../lib/api/schedule";
import {
  clock,
  formOf,
  newRuleForm,
  type RuleForm,
  ruleOf,
} from "../../lib/scheduleRule";

/** What the 「＋ 排程」 form holds: who, when, what (wiki 17 FR-sch-18). */
export type Form = RuleForm & {
  bot: string;
  task: string;
};

/** Local timestamp at `hour:00` on the day `dayMs` falls on. */
export function dateAtHour(dayMs: number, hour: number): number {
  const d = new Date(dayMs);
  d.setHours(hour, 0, 0, 0);
  return d.getTime();
}

/** A new form: weekly on today's weekday at 09:00 (the drawing in wiki 19). */
export function newForm(now: number, bot = "", task = ""): Form {
  return { ...newRuleForm(now), bot, task };
}

/** A new form pre-filled to the calendar slot's date, weekday, and clock time. */
export function formAtSlot(at: number): Form {
  return { ...newRuleForm(at), time: clock(at), bot: "", task: "" };
}

/** Pre-fill the schedule form from an existing scheduled workflow. */
export function formFromSchedule(s: Schedule, now: number): Form {
  return {
    ...formOf(s.rule, now),
    bot: s.bot !== null ? String(s.bot) : "",
    task: s.task,
  };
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

/** Number of non-trigger steps in a workflow graph. */
export function stepCount(g: Graph): number {
  return g.nodes.filter((n) => n.type !== "trigger").length;
}

/** Whether a schedule is backed by a multi-step workflow (more than trigger + 1 step). */
export function isMultiStepSchedule(g: Graph): boolean {
  return stepCount(g) > 1 || g.nodes.length > 2;
}

/** Whether a workflow has a Bot card, so 「誰」 and 「做什麼」 have a place to go. */
export function hasBotCard(g: Graph): boolean {
  return g.nodes.some((n) => n.type === "bot");
}

/**
 * Apply edited schedule fields onto an existing workflow graph: the trigger
 * and the first Bot card, if there is one. Every other card, line and note
 * stays as it is.
 */
export function applyFormToGraph(g: Graph, f: Form): Graph {
  const first = g.nodes.find((n) => n.type === "bot");
  const nodes = g.nodes.map((n) => {
    if (n.type === "trigger")
      return { ...n, on: "schedule" as const, rule: ruleOf(f) };
    if (n.type === "bot" && n === first)
      return { ...n, bot: Number(f.bot), task: f.task.trim() };
    return n;
  });
  return { ...g, nodes };
}

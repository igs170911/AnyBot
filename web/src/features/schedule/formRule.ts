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

/**
 * Apply edited schedule fields onto an existing workflow graph, preserving all
 * extra nodes, edges, and canvas notes for multi-step workflows.
 */
export function applyFormToGraph(g: Graph, f: Form): Graph {
  let updatedTrigger = false;
  let updatedBot = false;
  const nextRule = ruleOf(f);
  const botId = Number(f.bot);
  const task = f.task.trim();
  const nodes = g.nodes.map((n) => {
    if (!updatedTrigger && n.type === "trigger") {
      updatedTrigger = true;
      return { ...n, on: "schedule" as const, rule: nextRule };
    }
    if (!updatedBot && n.type === "bot") {
      updatedBot = true;
      return { ...n, bot: botId, task };
    }
    return n;
  });
  if (!updatedTrigger || !updatedBot) return graphOf(f);
  return { ...g, nodes };
}

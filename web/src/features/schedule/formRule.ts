import type { Graph } from "../../lib/api/flows";
import type { MissedChoice } from "../../lib/api/schedule";
import { newRuleForm, type RuleForm, ruleOf } from "../../lib/scheduleRule";

/** What the 「＋ 排程」 form holds: who, when, what (wiki 17 FR-sch-18). */
export type Form = RuleForm & {
  bot: string;
  task: string;
  missed: MissedChoice;
};

/** A new form: weekly on today's weekday at 09:00 (the drawing in wiki 19). */
export function newForm(now: number, bot = "", task = ""): Form {
  return { ...newRuleForm(now), bot, task, missed: "once" };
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

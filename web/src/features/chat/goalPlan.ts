// Protocol markers shared with `crates/agent/src/goal_words.rs` (Unicode escapes keep source ASCII for check-i18n).
export const PLAN_APPROVE = "\u7167\u9019\u500b\u8a08\u756b\u505a";
export const PLAN_CHANGE_PREFIX = "\u8a08\u756b\u8981\u6539\uff1a";
export const PLAN_ABANDON = "\u653e\u68c4\u8a08\u756b";
export const GOAL_ABANDON = "\u653e\u68c4\u76ee\u6a19";
/** The same goal again: it goes on with its notes. */
export const goalAgain = (title: string) => `/goal ${title}`;

const GOAL_PREFIX = ["\u76ee\u6a19\uff1a", "\u76ee\u6a19:"];
const PLAN_GOAL_PREFIX = [
  "\u8a08\u756b\u76ee\u6a19\uff1a",
  "\u8a08\u756b\u76ee\u6a19:",
];
const CRITERION_PREFIX = [
  "\u9a57\u6536\uff1a",
  "\u9a57\u6536:",
  "\u9a57\u6536\u689d\u4ef6\uff1a",
  "\u9a57\u6536\u689d\u4ef6:",
];
const SKIP_PREFIX = ["\u4e0d\u505a\uff1a", "\u4e0d\u505a:"];
const VERIFIED_MARK = "\uff08\u5df2\u9a57\u6536\uff09";

export type PlanStep = {
  text: string;
  done: boolean;
};

export type GoalPlanView =
  | {
      kind: "plan";
      title: string;
      criteria: string[];
      skip: string[];
      steps: PlanStep[];
    }
  | {
      kind: "goal";
      title: string;
      done: boolean;
      verified: boolean;
      criteria: string[];
      skip: string[];
      steps: PlanStep[];
    };

function stripPrefix(text: string, prefixes: string[]): string | null {
  for (const p of prefixes) {
    if (text.startsWith(p)) return text.slice(p.length).trim();
  }
  return null;
}

function parseLine(raw: string): {
  checkbox: boolean;
  done: boolean;
  text: string;
} {
  let t = raw.trim();
  if (t.startsWith("- ") || t.startsWith("* ")) t = t.slice(2).trimStart();
  for (const [mark, done] of [
    ["[ ]", false],
    ["[x]", true],
    ["[X]", true],
  ] as const) {
    if (t.startsWith(mark)) {
      return { checkbox: true, done, text: t.slice(mark.length).trim() };
    }
  }
  return { checkbox: false, done: false, text: t };
}

/** Parse work_notes Markdown into a structured plan or goal summary for the chat bar. */
export function parseGoalPlan(notes: string): GoalPlanView | null {
  if (!notes.trim()) return null;
  let planTitle: string | null = null;
  let goalTitle: string | null = null;
  let goalDone = false;
  let goalVerified = false;
  const criteria: string[] = [];
  const skip: string[] = [];
  const steps: PlanStep[] = [];

  for (const raw of notes.split("\n")) {
    const l = parseLine(raw);
    if (!l.text) continue;
    if (l.checkbox) {
      const plan = stripPrefix(l.text, PLAN_GOAL_PREFIX);
      if (plan !== null) {
        if (!l.done && planTitle === null) planTitle = plan;
        continue;
      }
      const goal = stripPrefix(l.text, GOAL_PREFIX);
      if (goal !== null) {
        if (goalTitle === null) {
          goalVerified = goal.endsWith(VERIFIED_MARK);
          goalTitle = goalVerified
            ? goal.slice(0, -VERIFIED_MARK.length).trimEnd()
            : goal;
          goalDone = l.done;
        }
        continue;
      }
    }
    const crit = stripPrefix(l.text, CRITERION_PREFIX);
    if (crit !== null) {
      criteria.push(crit);
      continue;
    }
    const sk = stripPrefix(l.text, SKIP_PREFIX);
    if (sk !== null) {
      skip.push(sk);
      continue;
    }
    if (l.checkbox) {
      steps.push({ text: l.text, done: l.done });
    }
  }

  if (planTitle !== null) {
    return { kind: "plan", title: planTitle, criteria, skip, steps };
  }
  if (goalTitle !== null) {
    return {
      kind: "goal",
      title: goalTitle,
      done: goalDone,
      verified: goalVerified,
      criteria,
      skip,
      steps,
    };
  }
  return null;
}

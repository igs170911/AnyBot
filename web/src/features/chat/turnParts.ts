import type { BotItem, StepLine } from "../../lib/chatTypes";

/** One line of the turn's working trail: what the Bot said on the way, or a tool it called. */
export type TrailPart =
  | { kind: "say"; text: string; key: string }
  | { kind: "step"; step: StepLine };

/**
 * A turn split into how it got there (folded), what it answers (the bubble) and, while it runs, a short line
 * it is writing that may still turn out to be said on the way (`live`): shown faintly with the process, never
 * as the answer, so nothing appears in the chat and then jumps into 「看過程」.
 */
export type TurnParts = {
  trail: TrailPart[];
  answer: string;
  said: number;
  live: string;
};

/** Longest text after the last call that still counts as a line said on the way while the turn runs. */
export const LIVE_MAX = 160;

/** Whether text written after the last call, while the turn runs, may still be a line said on the way. */
const tentative = (text: string) =>
  text.length <= LIVE_MAX && !text.includes("\n\n");

/**
 * Split a turn's text at its tool calls: the text written before a call is what the Bot said on
 * the way and goes in the trail next to the calls; the text after the last call is the answer.
 * A finished turn with nothing after its last call, a turn whose text the rules rewrote (`original`), or whose steps do not know where they were
 * called, keeps all its text as the answer.
 */
export function turnParts(
  item: Pick<BotItem, "text" | "steps" | "original"> & {
    status?: BotItem["status"];
  },
): TurnParts {
  const steps = item.steps ?? [];
  const text = item.text;
  const running = item.status === "running";
  const whole = { trail: steps.map(stepPart), answer: text, said: 0, live: "" };
  if (item.original) return whole;
  if (!steps.length) return running ? held(whole) : whole;
  if (steps.some((s) => typeof s.at !== "number")) return whole;
  const trail: TrailPart[] = [];
  let from = 0;
  let said = 0;
  for (const s of steps) {
    const to = Math.min(Math.max(s.at ?? 0, from), text.length);
    const say = text.slice(from, to).trim();
    if (say) {
      trail.push({ kind: "say", text: say, key: `say${s.id}` });
      said++;
    }
    trail.push(stepPart(s));
    from = to;
  }
  const answer = text.slice(from).trim();
  if (running) return held({ trail, answer, said, live: "" });
  // a finished turn that said nothing after its last call: the last thing it said is its answer; what it
  // said before stays in the trail (moving all of it out made folded lines jump back into the chat)
  if (!answer) return lastSayAnswers({ trail, answer, said, live: "" }, whole);
  return { trail, answer, said, live: "" };
}

/** While the turn runs, a short answer so far is held back as a live line. */
function held(p: TurnParts): TurnParts {
  return tentative(p.answer) ? { ...p, answer: "", live: p.answer } : p;
}

function lastSayAnswers(p: TurnParts, whole: TurnParts): TurnParts {
  const at = p.trail.map((x) => x.kind).lastIndexOf("say");
  const last = p.trail[at];
  if (last?.kind !== "say") return whole;
  return {
    trail: p.trail.filter((_, n) => n !== at),
    answer: last.text,
    said: p.said - 1,
    live: "",
  };
}

const stepPart = (step: StepLine): TrailPart => ({ kind: "step", step });

/** A trail of only tool lines. */
export const stepsOnly = (steps: StepLine[]): TrailPart[] =>
  steps.map(stepPart);

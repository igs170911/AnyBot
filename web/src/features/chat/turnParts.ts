import type { BotItem, StepLine } from "../../lib/chatTypes";

/** One line of the turn's working trail: what the Bot said on the way, or a tool it called. */
export type TrailPart =
  | { kind: "say"; text: string; key: string }
  | { kind: "step"; step: StepLine };

/** A turn split into how it got there (folded) and what it answers (the bubble). */
export type TurnParts = { trail: TrailPart[]; answer: string; said: number };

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
  const whole = { trail: steps.map(stepPart), answer: text, said: 0 };
  if (!steps.length || item.original) return whole;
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
  // a finished turn that said nothing after its last call: what it said is its answer
  if (!answer && item.status !== "running") return whole;
  return { trail, answer, said };
}

const stepPart = (step: StepLine): TrailPart => ({ kind: "step", step });

/** A trail of only tool lines. */
export const stepsOnly = (steps: StepLine[]): TrailPart[] =>
  steps.map(stepPart);

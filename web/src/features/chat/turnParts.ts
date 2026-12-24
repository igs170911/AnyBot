import type { BotItem, StepLine } from "../../lib/chatTypes";
import { splitNext } from "./nextSteps";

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

/** The parts, and what the Bot offers to do next (taken off the end of its answer). */
export type Turn = TurnParts & { next: string[] };

/** Longest text after the last call that still counts as a line said on the way while the turn runs. */
export const LIVE_MAX = 160;

/** Whether text written on the way is a short transitional line rather than substantial answer content. */
const tentative = (text: string) =>
  text.length <= LIVE_MAX && !text.includes("\n\n") && !text.includes("```");

/**
 * Split a turn's text at its tool calls: a short transitional line written before a call goes
 * in the trail next to the calls; substantial content (multi-paragraph, fenced code, or longer
 * than LIVE_MAX) always stays in the answer so it never appears and then disappears into 「看過程」
 * when a later tool such as `remember` runs.
 */
export function turnParts(item: Shown): Turn {
  const p = parted(item);
  return {
    ...p,
    ...splitNext(p.answer),
    live: splitNext(p.live).answer,
  };
}

type Shown = Pick<BotItem, "text" | "steps" | "original"> & {
  status?: BotItem["status"];
};

function parted(item: Shown): TurnParts {
  const steps = item.steps ?? [];
  const text = item.text;
  const running = item.status === "running";
  const whole = { trail: steps.map(stepPart), answer: text, said: 0, live: "" };
  if (item.original) return whole;
  if (!steps.length) return running ? held(whole) : whole;
  if (steps.some((s) => typeof s.at !== "number")) return whole;
  const trail: TrailPart[] = [];
  const kept: string[] = [];
  let from = 0;
  let said = 0;
  for (const s of steps) {
    const to = Math.min(Math.max(s.at ?? 0, from), text.length);
    const say = text.slice(from, to).trim();
    if (say) {
      if (tentative(say)) {
        trail.push({ kind: "say", text: say, key: `say${s.id}` });
        said++;
      } else {
        kept.push(say);
      }
    }
    trail.push(stepPart(s));
    from = to;
  }
  const tail = text.slice(from).trim();
  if (running) {
    if (!kept.length) return held({ trail, answer: tail, said, live: "" });
    const answer = kept.join("\n\n");
    return tentative(tail)
      ? { trail, answer, said, live: tail }
      : {
          trail,
          answer: tail ? `${answer}\n\n${tail}` : answer,
          said,
          live: "",
        };
  }
  const answer = tail ? [...kept, tail].join("\n\n") : kept.join("\n\n");
  // a finished turn that said nothing substantial: the last thing it said is its answer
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

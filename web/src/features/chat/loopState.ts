import type { ServerEvent } from "../../lib/api";
import type {
  ApprovalCardData,
  BotItem,
  ChatItem,
  LoopCard,
  ResumeTool,
  StepDetail,
  StepLine,
  ToolState,
} from "../../lib/chatTypes";
import type { GoalVerdict } from "../../lib/generated/api";
import type { ChatState } from "./chatState";

type Body = Record<string, unknown>;

const str = (v: unknown) => (typeof v === "string" ? v : "");
const num = (v: unknown) => (typeof v === "number" ? v : 0);

function mapBot(
  items: ChatItem[],
  turn: number | null,
  f: (b: BotItem) => BotItem,
): ChatItem[] {
  return items.map((i) => (i.kind === "bot" && i.turn_id === turn ? f(i) : i));
}

function mapStep(
  steps: StepLine[] | undefined,
  id: string,
  f: (s: StepLine) => StepLine,
): StepLine[] {
  return (steps ?? []).map((s) => (s.id === id ? f(s) : s));
}

/** The approval card a `gate.asked` event shows. */
export function approvalOf(b: Body): ApprovalCardData {
  const list = (v: unknown) => (Array.isArray(v) ? (v as never[]) : []);
  const rule = b.rule && typeof b.rule === "object" ? (b.rule as never) : null;
  return {
    kind: "approve",
    id: str(b.id),
    thread_id: num(b.thread_id),
    tool: str(b.tool),
    machine: str(b.machine) || "host",
    mode: str(b.mode),
    why: str(b.why),
    unreadable: typeof b.unreadable === "string" ? b.unreadable : null,
    rule,
    shown: str(b.shown),
    actions: list(b.actions),
    drafts: list(b.drafts),
    allow_always: typeof b.allow_always === "boolean" ? b.allow_always : null,
    warning: typeof b.warning === "string" ? b.warning : null,
    deadline_ms: num(b.deadline_ms),
  };
}

/** The card a `loop.paused` event shows. */
export function cardOf(b: Body): LoopCard | null {
  if (b.kind === "limit")
    return { kind: "limit", steps: num(b.steps), limit: num(b.limit) };
  if (b.kind === "ask")
    return {
      kind: "ask",
      id: str(b.id),
      question: str(b.question),
      choices: Array.isArray(b.choices) ? b.choices.map(str) : [],
      deadline_ms: num(b.deadline_ms),
      show: typeof b.show === "string" ? b.show : null,
    };
  if (b.kind !== "stuck") return null;
  return {
    kind: "stuck",
    reason: str(b.reason),
    summary: str(b.summary),
    tried: str(b.tried),
    why: str(b.why),
    methods: Array.isArray(b.methods) ? b.methods.map(str) : [],
    need: str(b.need),
  };
}

/** The check of the goal a `goal.verdict` event says. */
export function verdictOf(b: Body): GoalVerdict {
  return {
    scope: b.scope === "check" ? "check" : "goal",
    passed: b.passed === true,
    gaps: Array.isArray(b.gaps) ? b.gaps.map(str) : [],
    round: num(b.round) || 1,
    needs_person: b.needs_person === true,
    unclear: b.unclear === true,
  };
}

/** The unfinished tools a `turn.ended` event lists. */
export function resumeOf(b: Body): ResumeTool[] {
  if (!Array.isArray(b.resume)) return [];
  return (b.resume as Body[]).map((t) => ({
    name: str(t.name),
    state: str(t.state) === "maybe" ? "maybe" : "not_run",
  }));
}

/** A turn ended: no tool is waiting or running any more, and no card is open. */
export function closeSteps(steps: StepLine[] | undefined): StepLine[] {
  return (steps ?? []).map((s) =>
    s.state === "waiting" || s.state === "running"
      ? { ...s, state: "stopped" }
      : s,
  );
}

/**
 * Apply an event of the agent loop (a tool step, a card, a summary).
 * `null` when the event is not one of those.
 */
export function applyLoopEvent(
  state: ChatState,
  ev: ServerEvent,
): ChatState | null {
  const b = (ev.body ?? {}) as Body;
  const id = str(b.id);
  const next = { ...state, lastSeq: ev.seq };
  switch (ev.kind) {
    case "tool.call": {
      // `at`: how much of the text was written when the call was made (what the projection says)
      const step = (at: number): StepLine => ({
        id,
        name: str(b.name),
        args: b.args ?? null,
        state: "waiting",
        result: null,
        duration_ms: null,
        seq: ev.seq,
        at,
      });
      return {
        ...next,
        items: mapBot(state.items, ev.turn_id, (i) => ({
          ...i,
          steps: [...(i.steps ?? []), step(i.text.length)],
        })),
      };
    }
    case "step.model": {
      // a call started while the model was still writing it was recorded with what was written then: the step
      // that names it has the whole call
      const calls = Array.isArray(b.calls) ? (b.calls as Body[]) : [];
      return {
        ...next,
        items: mapBot(state.items, ev.turn_id, (i) => ({
          ...i,
          steps: (i.steps ?? []).map((s) => {
            const c = calls.find((x) => str(x.id) === s.id);
            return c ? { ...s, args: c.args ?? null } : s;
          }),
        })),
      };
    }
    case "tool.started":
      return {
        ...next,
        items: mapBot(state.items, ev.turn_id, (i) => ({
          ...i,
          steps: mapStep(i.steps, id, (s) => ({ ...s, state: "running" })),
        })),
      };
    case "tool.progress":
      return {
        ...next,
        items: mapBot(state.items, ev.turn_id, (i) => ({
          ...i,
          steps: mapStep(i.steps, id, (s) => ({
            ...s,
            live: str(b.text) || s.live,
            detail: (b.detail as StepDetail | undefined) ?? s.detail,
          })),
        })),
      };
    case "tool.finished":
      return {
        ...next,
        items: mapBot(state.items, ev.turn_id, (i) => ({
          ...i,
          steps: mapStep(i.steps, id, (s) => ({
            ...s,
            state: str(b.outcome) as ToolState,
            result: str(b.text),
            live: null,
            detail: (b.detail as StepDetail | undefined) ?? null,
            duration_ms: num(b.duration_ms),
          })),
        })),
      };
    case "goal.verdict":
      return {
        ...next,
        items: mapBot(state.items, ev.turn_id, (i) => ({
          ...i,
          verdict: verdictOf(b),
        })),
      };
    case "loop.paused":
      return {
        ...next,
        items: mapBot(state.items, ev.turn_id, (i) => ({
          ...i,
          card: cardOf(b),
        })),
      };
    case "gate.asked":
      return {
        ...next,
        items: mapBot(state.items, ev.turn_id, (i) => ({
          ...i,
          card: approvalOf(b),
        })),
      };
    case "gate.answered":
      return {
        ...next,
        items: mapBot(state.items, ev.turn_id, (i) => ({
          ...i,
          card: i.card?.kind === "approve" ? null : i.card,
          steps: mapStep(i.steps, id, (s) => ({
            ...s,
            decision: str(b.choice),
          })),
        })),
      };
    case "loop.resolved":
      return {
        ...next,
        items: mapBot(state.items, ev.turn_id, (i) => ({ ...i, card: null })),
      };
    case "context.summary":
      return {
        ...next,
        items: [
          ...state.items,
          {
            kind: "summary",
            seq: ev.seq,
            at_ms: ev.at_ms,
            text: str(b.text),
          },
        ],
      };
    default:
      return null;
  }
}

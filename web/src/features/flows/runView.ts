import { t } from "../../i18n";
import type { FlowRun, FlowStep, StepState } from "../../lib/api/flowRuns";
import type { Graph, NodeId } from "../../lib/api/flows";
import type { Status } from "../../ui/StatusPill";
import { type BotName, cardText } from "./cardText";

/** The pill a card's state shows (FR-wf-16). */
export const STEP_PILL: Record<StepState, Status> = {
  done: "ok",
  running: "running",
  waiting: "wait",
  failed: "error",
  skipped: "untested",
  stopped: "untested",
  interrupted: "error",
};

/** A card's conversation in a run: the Bot that talked and the thread. */
export type StepChat = { bot: number; thread: number };

/** Where a card's conversation is, once its Bot has started one (a running step has it too). */
export function stepChat(s: FlowStep, g: Graph): StepChat | null {
  const n = g.nodes.find((x) => x.id === s.node);
  if (!s.thread_id || !n) return null;
  const bot =
    n.type === "bot"
      ? n.bot
      : n.type === "check" && n.judge.by === "bot"
        ? n.judge.bot
        : null;
  return bot ? { bot, thread: s.thread_id } : null;
}

/** The run the canvas shows: the latest one. */
export type RunView = {
  run: FlowRun | null;
  /** Each card's state in that run (FR-wf-16). */
  states: Map<NodeId, StepState>;
  /** Each card's conversation in that run, watched live while it runs. */
  chats: Map<NodeId, StepChat>;
  /** Whether 執行 is 停止 now. */
  going: boolean;
  /** 「等你確認：…」 (FR-wf-8). */
  waiting: string | null;
  /** The card a run stopped at when AnyBot was closed (FR-wf-17). */
  stoppedAt: string | null;
};

export function runView(
  run: FlowRun | null,
  g: Graph,
  bots: BotName[],
): RunView {
  const states = new Map<NodeId, StepState>();
  const chats = new Map<NodeId, StepChat>();
  for (const s of run?.steps ?? []) {
    states.set(s.node, s.state);
    const c = stepChat(s, g);
    if (c) chats.set(s.node, c);
  }
  const node = (id: NodeId | undefined) => g.nodes.find((n) => n.id === id);
  let waiting: string | null = null;
  if (run?.state === "waiting") {
    const s = run.steps.find((x) => x.state === "waiting");
    const n = node(s?.node);
    waiting = n?.type === "approve" ? n.prompt : "";
  }
  let stoppedAt: string | null = null;
  if (run?.state === "interrupted") {
    const s =
      run.steps.find((x) => x.state === "interrupted") ?? run.steps.at(-1);
    const n = node(s?.node);
    stoppedAt = n ? cardText(n, bots).title : "";
  }
  const going =
    run?.state === "running" ||
    run?.state === "queued" ||
    run?.state === "waiting";
  return { run, states, chats, going, waiting, stoppedAt };
}

/** Who started a run: 你按的, a Bot's name, 定時, 網頁有變化, Webhook. */
export function byText(by: string, bots: BotName[]): string {
  if (by.startsWith("bot")) {
    const id = Number(by.split(":")[1]);
    return bots.find((b) => b.id === id)?.name ?? t("flows.by.bot");
  }
  if (
    by === "schedule" ||
    by === "webhook" ||
    by === "watch" ||
    by === "manual"
  )
    return t(`flows.by.${by}`);
  return by;
}

/** How long a step took, in seconds with one decimal under ten. */
export function tookText(ms: number | null): string {
  if (ms === null) return "";
  const s = ms / 1000;
  return t("flows.took", { s: s < 10 ? s.toFixed(1) : Math.round(s) });
}

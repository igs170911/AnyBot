import type { Now, NowFlow, NowThread, NowWaiting } from "./api/now";

/** One conversation as `/now` lists it; override what a test cares about. */
export function nowThread(
  id: number,
  over: Partial<NowThread> = {},
): NowThread {
  const at = Date.now();
  return {
    thread_id: id,
    bot_id: 1,
    title: `Thread${id}`,
    text: "do it",
    status: "done",
    started_ms: at,
    last_ms: at,
    ended_ms: null,
    steps: 0,
    stuck: false,
    unseen: false,
    line: "",
    error: null,
    ...over,
  };
}

export function nowWaiting(
  id: number,
  over: Partial<NowWaiting> = {},
): NowWaiting {
  return { ...nowThread(id, { status: "waiting" }), ask: null, ...over };
}

export function nowFlow(id: number, over: Partial<NowFlow> = {}): NowFlow {
  return {
    run_id: id,
    flow_id: 5,
    name: "Morning",
    state: "waiting",
    prompt: "Send it?",
    since_ms: Date.now(),
    ...over,
  };
}

export function nowOf(over: Partial<Now> = {}): Now {
  return { waiting: [], flows: [], running: [], recent: [], ...over };
}

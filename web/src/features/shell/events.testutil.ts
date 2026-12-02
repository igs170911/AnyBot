import type { ServerEvent } from "../../lib/api";

/** Test stand-in for lib/eventStream: `emit` calls every subscriber. Use with
 * `vi.mock("../../lib/eventStream", async () => (await import("../shell/events.testutil")).eventStreamMock)`. */
const taps = new Set<(e: ServerEvent) => void>();
let seq = 0;

export const link = {
  value: "online" as "connecting" | "online" | "reconnecting",
};
export const started = { start: 0, stop: 0 };

export function emit(kind: string, over: Partial<ServerEvent> = {}) {
  const ev: ServerEvent = {
    seq: ++seq,
    at_ms: Date.now(),
    kind,
    actor: "bot",
    body: null,
    client_id: null,
    thread_id: null,
    turn_id: null,
    bot_id: null,
    ...over,
  };
  for (const f of [...taps]) f(ev);
}

export const eventStreamMock = {
  onServerEvent: (fn: (e: ServerEvent) => void) => {
    taps.add(fn);
    return () => taps.delete(fn);
  },
  startEvents: () => {
    started.start++;
  },
  stopEvents: () => {
    started.stop++;
  },
  useEvents: () => ({ link: link.value, latest: [] }),
  eventsStarted: () => Promise.resolve(),
  freshId: () => "id",
};

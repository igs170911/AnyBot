import type { Bot, ChatItem, MessagesPage, ServerEvent } from "./api";
import type { BotItem } from "./chatTypes";

/** Test kit: a pushable event stream (for vi.mock) and builders for chat data. */
const taps = new Set<(e: ServerEvent) => void>();
let seq = 1000;

export function streamMock(real: Record<string, unknown>) {
  return {
    ...real,
    eventsStarted: () => Promise.resolve(),
    onServerEvent: (fn: (e: ServerEvent) => void) => {
      taps.add(fn);
      return () => taps.delete(fn);
    },
  };
}

export function push(
  kind: string,
  body: object,
  over: Partial<ServerEvent> = {},
): void {
  const e: ServerEvent = {
    seq: ++seq,
    at_ms: 0,
    kind,
    actor: "bot",
    body,
    client_id: null,
    bot_id: 1,
    thread_id: 1,
    turn_id: null,
    ...over,
  };
  for (const t of [...taps]) t(e);
}

export const tapCount = () => taps.size;

export const mkBot = (over: Partial<Bot> = {}): Bot => ({
  id: 1,
  name: "Ada",
  description: "",
  instructions: "",
  face: { color: "#336699" } as Bot["face"],
  pinned: false,
  sort: 0,
  group_id: null,
  deleted: false,
  kind: "bot",
  members: [],
  ...over,
});

export const userItem = (s: number, text: string): ChatItem => ({
  kind: "user",
  seq: s,
  at_ms: 1_700_000_000_000,
  text,
  attachments: [],
  memory: [],
});

export const botItem = (s: number, text: string, over = {}): BotItem => ({
  kind: "bot",
  turn_id: s,
  seq: s,
  end_seq: s,
  at_ms: 1_700_000_000_000,
  text,
  status: "done",
  interrupted: false,
  model: null,
  duration_ms: null,
  input: null,
  output: null,
  error: null,
  notes: [],
  steps: [],
  resume: [],
  speaker: null,
  nth: null,
  total: null,
  versions: [],
  reactions: [],
  ...over,
});

export const mkPage = (over: Partial<MessagesPage> = {}): MessagesPage => ({
  items: [],
  queue: [],
  running: false,
  queued: false,
  has_more: false,
  next_before: null,
  last_seq: 0,
  inherited: [],
  forked_from: null,
  read_seq: 0,
  work_notes: null,
  ...over,
});

/** jsdom lacks these: install stand-ins; the returned function restores. */
export function stubBrowser(): () => void {
  const w = window as unknown as Record<string, unknown>;
  const proto = Element.prototype as unknown as Record<string, unknown>;
  const saved = {
    mm: w.matchMedia,
    ro: w.ResizeObserver,
    io: w.IntersectionObserver,
    sv: proto.scrollIntoView,
  };
  w.matchMedia = (q: string) => ({
    matches: false,
    media: q,
    addEventListener() {},
    removeEventListener() {},
    addListener() {},
    removeListener() {},
    onchange: null,
    dispatchEvent: () => false,
  });
  w.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  w.IntersectionObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  proto.scrollIntoView = () => {};
  return () => {
    w.matchMedia = saved.mm;
    w.ResizeObserver = saved.ro;
    w.IntersectionObserver = saved.io;
    proto.scrollIntoView = saved.sv;
  };
}

import { describe, expect, it } from "vitest";
import type { BotItem, ChatItem } from "../../lib/api";
import { firstUnread, reactTo } from "./reactionState";

const bot = (seq: number, over: Partial<BotItem> = {}): BotItem => ({
  kind: "bot",
  turn_id: seq,
  seq,
  end_seq: seq + 1,
  at_ms: 0,
  text: "答",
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

describe("reactTo", () => {
  it("adds and removes an emoji on one answer only", () => {
    const items: ChatItem[] = [bot(2), bot(5)];
    const on = reactTo(items, 5, "👍", true);
    expect((on[1] as BotItem).reactions).toEqual(["👍"]);
    expect((on[0] as BotItem).reactions).toEqual([]);
    const twice = reactTo(on, 5, "👍", true);
    expect((twice[1] as BotItem).reactions).toEqual(["👍"]);
    const off = reactTo(on, 5, "👍", false);
    expect((off[1] as BotItem).reactions).toEqual([]);
  });
  it("finds an answer inside the versions", () => {
    const items: ChatItem[] = [bot(7, { versions: [bot(2)] })];
    const on = reactTo(items, 2, "🎉", true) as BotItem[];
    expect(on[0]?.versions[0]?.reactions).toEqual(["🎉"]);
  });
});

describe("firstUnread", () => {
  const items: ChatItem[] = [bot(2), bot(10), bot(20)];
  // FR-chat-32
  it("is the first answer that ended after the read mark", () => {
    expect(firstUnread(items, 11)).toBe(20);
    expect(firstUnread(items, 0)).toBe(2);
  });
  it("is null when everything was read or the answer is still running", () => {
    expect(firstUnread(items, 21)).toBeNull();
    expect(firstUnread([bot(2, { status: "running" })], 0)).toBeNull();
  });
});

// FR-chat-18
describe("reactTo on a message of the person", () => {
  const user = (seq: number): ChatItem => ({
    kind: "user",
    seq,
    at_ms: 0,
    text: "嗨",
    attachments: [],
    memory: [],
  });
  it("keeps the Bot's emoji apart, once each, and takes it off again", () => {
    const on = reactTo([user(1), bot(2)], 1, "👍", true);
    const again = reactTo(on, 1, "👍", true);
    expect(again).toEqual(on);
    expect((on[0] as { bot_reactions?: string[] }).bot_reactions).toEqual([
      "👍",
    ]);
    expect((on[1] as BotItem).reactions).toEqual([]);
    const off = reactTo(on, 1, "👍", false);
    expect((off[0] as { bot_reactions?: string[] }).bot_reactions).toEqual([]);
  });
});

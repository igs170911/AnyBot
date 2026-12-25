import type { Bot, ChatThread } from "./api";

/** A Bot as `/bots` lists it; override what a test cares about. */
export function bot(id: number, over: Partial<Bot> = {}): Bot {
  return {
    id,
    name: `Bot${id}`,
    description: "",
    instructions: "",
    face: { shape: "blob", color: "#c06244" } as Bot["face"],
    pinned: false,
    sort: id,
    group_id: null,
    deleted: false,
    kind: "bot",
    members: [],
    ...over,
  };
}

/** A thread as the lists return it. */
export function thread(
  id: number,
  botId: number,
  over: Partial<ChatThread> = {},
): ChatThread {
  return {
    id,
    bot_id: botId,
    title: `Thread${id}`,
    title_custom: null,
    state: "idle" as ChatThread["state"],
    running: false,
    archived: false,
    updated_ms: 1_700_000_000_000 + id,
    forked_from: null,
    project: null,
    ...over,
  };
}

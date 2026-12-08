import { describe, expect, it } from "vitest";
import type { ChatItem, ServerEvent } from "../../lib/api";
import {
  addPending,
  applyEvent,
  emptyChat,
  itemFor,
  lastUserText,
  markSent,
  pendingStatus,
  queuedStatus,
  setPendingFailed,
} from "./chatState";
import { keyAction, sendMode } from "./keys";

let n = 0;
const ev = (
  kind: string,
  body: object,
  turn: number | null = null,
): ServerEvent => ({
  seq: ++n,
  at_ms: 0,
  kind,
  actor: "bot",
  body,
  client_id: null,
  bot_id: 1,
  thread_id: 1,
  turn_id: turn,
});

describe("keys", () => {
  const k = (o: Partial<Parameters<typeof keyAction>[0]>) => ({
    key: "Enter",
    shiftKey: false,
    metaKey: false,
    ctrlKey: false,
    isComposing: false,
    ...o,
  });
  // FR-chat-1
  it("enter_rules", () => {
    expect(keyAction(k({}), false)).toBe("send");
    expect(keyAction(k({ shiftKey: true }), false)).toBe("none");
    expect(keyAction(k({ isComposing: true }), false)).toBe("none");
    expect(keyAction(k({}), true)).toBe("none");
    expect(keyAction(k({ ctrlKey: true }), false)).toBe("alt");
    expect(keyAction(k({ metaKey: true }), true)).toBe("alt");
    expect(keyAction(k({ key: "a" }), false)).toBe("none");
    // while the Bot works the plain way cuts in, the other way waits
    expect(sendMode("send", true)).toBe("now");
    expect(sendMode("alt", true)).toBe("queue");
    expect(sendMode("send", false)).toBe("queue");
    expect(sendMode("alt", false)).toBe("queue");
  });
});

describe("jump target", () => {
  it("item_for_picks_the_last_item_starting_before_seq", () => {
    const user = (seq: number): ChatItem => ({
      kind: "user",
      attachments: [],
      memory: [],
      seq,
      at_ms: 0,
      text: "",
    });
    const items = [user(2), user(10), user(20)];
    expect(itemFor(items, 1)).toBeUndefined();
    expect(itemFor(items, 15)?.seq).toBe(10);
    expect(itemFor(items, 99)?.seq).toBe(20);
  });
});

describe("lastUserText", () => {
  const user = (seq: number, text: string): ChatItem => ({
    kind: "user",
    attachments: [],
    memory: [],
    seq,
    at_ms: 0,
    text,
  });
  it("arrow_up_takes_last_user_message", () => {
    const items = [user(1, "甲"), user(2, "乙")];
    expect(lastUserText(items, [])).toBe("乙");
    expect(lastUserText([], [user(1, "舊")])).toBe("舊");
    expect(lastUserText([], [])).toBe("");
  });
});

describe("message states", () => {
  // FR-chat-10
  it("pending_bubble_states", () => {
    const m = {
      clientId: "c",
      text: "嗨",
      mode: "queue" as const,
      failed: false,
    };
    let s = addPending(emptyChat, m);
    expect(pendingStatus(s.pending[0] ?? m)).toBe("傳送中…");
    s = markSent(s, "c");
    expect(pendingStatus(s.pending[0] ?? m)).toBe("已送出");
    s = setPendingFailed(s, "c", true);
    expect(pendingStatus(s.pending[0] ?? m)).toBe("沒送出去");
    const q = { seq: 1, at_ms: 0, text: "x", now: false, attachments: [] };
    expect(queuedStatus(q)).toBe("排隊中，這輪做完再處理");
    expect(queuedStatus({ ...q, now: true })).toBe("已插話，下一步會看到");
  });
  it("queue_event_carries_now", () => {
    const s = applyEvent(
      emptyChat,
      ev("interject.queued", { text: "快", now: true }),
    );
    expect(s.queue[0]?.now).toBe(true);
  });
});

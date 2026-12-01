import { describe, expect, it } from "vitest";
import type { ServerEvent } from "../../lib/api";
import { applyEvent, emptyChat, metaLine, moodOf } from "./chatState";
import { keyAction } from "./keys";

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
  thread_id: 1,
  turn_id: turn,
});

describe("chat state", () => {
  it("chat_state_grows_with_deltas", () => {
    let s = emptyChat;
    s = applyEvent(s, ev("chat.user", { text: "嗨" }));
    s = applyEvent(s, ev("turn.started", { model: "m" }, 1));
    expect(s.running).toBe(true);
    expect(moodOf(s)).toBe("think");
    s = applyEvent(s, ev("text.delta", { text: "你" }, 1));
    s = applyEvent(s, ev("text.delta", { text: "好" }, 1));
    expect(moodOf(s)).toBe("type");
    s = applyEvent(s, ev("text.done", { text: "你好", interrupted: false }, 1));
    s = applyEvent(
      s,
      ev(
        "turn.ended",
        { reason: "done", duration_ms: 2500, usage: { input: 3, output: 4 } },
        1,
      ),
    );
    expect(s.running).toBe(false);
    expect(moodOf(s)).toBe("done");
    const bot = s.items[1];
    expect(bot?.kind === "bot" && metaLine(bot)).toBe("m · 2.5 秒 · 7 token");
  });

  it("chat_state_skips_old_events_and_tracks_queue", () => {
    let s = applyEvent(emptyChat, ev("chat.user", { text: "a" }));
    const old = { ...ev("chat.user", { text: "b" }), seq: 1 };
    expect(applyEvent(s, old)).toBe(s);
    const q = ev("interject.queued", { text: "排隊" });
    s = applyEvent(s, q);
    expect(s.queue).toHaveLength(1);
    s = applyEvent(s, ev("interject.cancelled", { queue_seq: q.seq }));
    expect(s.queue).toHaveLength(0);
  });

  it("chat_state_marks_failed_turns", () => {
    let s = applyEvent(emptyChat, ev("turn.started", {}, 2));
    s = applyEvent(
      s,
      ev(
        "turn.ended",
        { reason: "failed", error_kind: "x", message: "壞了" },
        2,
      ),
    );
    expect(moodOf(s)).toBe("fail");
  });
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
  it("enter_rules", () => {
    expect(keyAction(k({}), false)).toBe("send");
    expect(keyAction(k({ shiftKey: true }), false)).toBe("none");
    expect(keyAction(k({ isComposing: true }), false)).toBe("none");
    expect(keyAction(k({}), true)).toBe("none");
    expect(keyAction(k({ ctrlKey: true }), false)).toBe("interject");
    expect(keyAction(k({ metaKey: true }), true)).toBe("interject");
    expect(keyAction(k({ key: "a" }), false)).toBe("none");
  });
});

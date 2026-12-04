import { describe, expect, it } from "vitest";
import type { ChatItem, ServerEvent } from "../../lib/api";
import {
  addPending,
  applyEvent,
  emptyChat,
  metaLine,
  moodOf,
  nowAnswering,
  prepend,
  setPendingFailed,
  speakerTags,
} from "./chatState";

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

describe("chat state", () => {
  // FR-rule-6
  it("an_answer_the_rules_changed_keeps_what_the_model_said", () => {
    let s = applyEvent(emptyChat, ev("turn.started", { model: "m" }, 1));
    s = applyEvent(s, ev("text.delta", { text: "這是軟體" }, 1));
    s = applyEvent(
      s,
      ev(
        "text.done",
        { text: "這是軟體", interrupted: false, original: "这是软件" },
        1,
      ),
    );
    const item = s.items.find((i) => i.kind === "bot");
    expect(item?.kind === "bot" && item.original).toBe("这是软件");
  });

  it("pending_message_confirmed_by_event", () => {
    let s = addPending(emptyChat, {
      clientId: "c1",
      text: "嗨",
      mode: "queue",
      failed: false,
    });
    expect(s.pending).toHaveLength(1);
    s = applyEvent(s, { ...ev("chat.user", { text: "嗨" }), client_id: "c1" });
    expect(s.pending).toHaveLength(0);
    expect(s.items.filter((i) => i.kind === "user")).toHaveLength(1);
    s = addPending(s, {
      clientId: "c2",
      text: "再",
      mode: "now",
      failed: false,
    });
    s = applyEvent(s, {
      ...ev("interject.queued", { text: "再" }),
      client_id: "c2",
    });
    expect(s.pending).toHaveLength(0);
    expect(s.queue).toHaveLength(1);
  });

  it("failed_send_can_retry", () => {
    const m = {
      clientId: "c1",
      text: "嗨",
      mode: "queue" as const,
      failed: false,
    };
    let s = setPendingFailed(addPending(emptyChat, m), "c1", true);
    expect(s.pending[0]?.failed).toBe(true);
    // retrying keeps the same client_id and shows it as sending again
    s = setPendingFailed(s, "c1", false);
    expect(s.pending).toHaveLength(1);
    expect(s.pending[0]).toMatchObject({ clientId: "c1", failed: false });
  });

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

  // the face at the screen (second half of FR scr 14, the drawer is #127)
  it("the_face_shows_the_screen_while_a_computer_step_runs", () => {
    let s = applyEvent(emptyChat, ev("turn.started", { model: "m" }, 1));
    s = applyEvent(
      s,
      ev("tool.call", { id: "c1", name: "computer", args: {} }, 1),
    );
    s = applyEvent(s, ev("tool.started", { id: "c1" }, 1));
    expect(moodOf(s)).toBe("screen");
    s = applyEvent(
      s,
      ev("tool.finished", { id: "c1", outcome: "done", text: "ok" }, 1),
    );
    expect(moodOf(s)).not.toBe("screen");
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

  it("chat_state_applies_a_reaction_event_live", () => {
    let s = applyEvent(emptyChat, ev("turn.started", {}, 2));
    const target = s.items[0]?.seq ?? 0;
    s = applyEvent(
      s,
      ev("chat.reaction", { target_seq: target, emoji: "👍", on: true }),
    );
    const a = s.items[0];
    expect(a?.kind === "bot" && a.reactions).toEqual(["👍"]);
    s = applyEvent(
      s,
      ev("chat.reaction", { target_seq: target, emoji: "👍", on: false }),
    );
    const b = s.items[0];
    expect(b?.kind === "bot" && b.reactions).toEqual([]);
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

describe("group chat", () => {
  const started = (turn: number, speaker: number, nth: number, total: number) =>
    ev("turn.started", { speaker, nth, total }, turn);

  it("group_turns_carry_the_speaker_and_stay_busy_until_the_last", () => {
    let s = applyEvent(emptyChat, started(1, 7, 1, 2));
    expect(nowAnswering(s)).toEqual({ speaker: 7, nth: 1, total: 2 });
    s = applyEvent(s, ev("turn.ended", { reason: "done", usage: {} }, 1));
    // another member answers next: no gap in the busy state
    expect(s.running).toBe(true);
    expect(nowAnswering(s)).toBeNull();
    s = applyEvent(s, started(2, 8, 2, 2));
    s = applyEvent(s, ev("turn.ended", { reason: "done", usage: {} }, 2));
    expect(s.running).toBe(false);
  });

  it("a_stopped_group_turn_ends_the_round", () => {
    let s = applyEvent(emptyChat, started(1, 7, 1, 3));
    s = applyEvent(s, ev("turn.ended", { reason: "stopped", usage: {} }, 1));
    expect(s.running).toBe(false);
  });

  it("the_hand_off_limit_leaves_a_line_and_ends_the_round", () => {
    let s = applyEvent(emptyChat, started(1, 7, 1, 2));
    s = applyEvent(s, ev("chat.notice", { text: "交棒太多次，先停在這裡" }));
    expect(s.running).toBe(false);
    expect(s.items.at(-1)).toMatchObject({ kind: "notice" });
  });

  it("only_the_first_reply_of_a_run_by_one_member_is_labelled", () => {
    let s = applyEvent(emptyChat, started(1, 7, 1, 3));
    s = applyEvent(s, started(2, 7, 2, 3));
    s = applyEvent(s, started(3, 8, 3, 3));
    expect(speakerTags(s.items)).toEqual([true, false, true]);
  });

  it("a_turn_note_stays_with_the_reply_and_zero_tokens_are_not_shown", () => {
    let s = applyEvent(emptyChat, started(1, 7, 1, 1));
    s = applyEvent(s, ev("turn.note", { text: "換不了模型" }, 1));
    s = applyEvent(
      s,
      ev("turn.ended", { reason: "done", usage: { input: 0, output: 0 } }, 1),
    );
    const bot = s.items.at(-1);
    expect(bot?.kind === "bot" && bot.notes).toEqual(["換不了模型"]);
    expect(bot?.kind === "bot" && metaLine(bot)).not.toContain("token");
  });

  it("regenerate_event_makes_versions", () => {
    let s = applyEvent(emptyChat, ev("chat.user", { text: "問" }));
    s = applyEvent(s, ev("turn.started", { model: "a" }, 1));
    s = applyEvent(s, ev("text.done", { text: "舊" }, 1));
    s = applyEvent(s, ev("turn.ended", { reason: "done" }, 1));
    s = applyEvent(s, ev("turn.started", { model: "a", regenerates: 1 }, 2));
    s = applyEvent(s, ev("text.delta", { text: "新" }, 2));
    expect(s.items).toHaveLength(2);
    const last = s.items[1];
    expect(last?.kind === "bot" && last.turn_id).toBe(2);
    if (last?.kind !== "bot") throw new Error("not a reply");
    expect(last.text).toBe("新");
    expect(last.versions.map((v) => v.text)).toEqual(["舊"]);
    s = applyEvent(s, ev("turn.ended", { reason: "done" }, 2));
    s = applyEvent(s, ev("turn.started", { regenerates: 2 }, 3));
    const third = s.items[1];
    expect(third?.kind === "bot" && third.versions.length).toBe(2);
  });

  it("a_failed_answer_without_text_is_not_kept_as_a_version", () => {
    let s = applyEvent(emptyChat, ev("chat.user", { text: "問" }));
    s = applyEvent(s, ev("turn.started", {}, 1));
    s = applyEvent(s, ev("turn.ended", { reason: "failed", message: "壞" }, 1));
    s = applyEvent(s, ev("turn.started", { regenerates: 1 }, 2));
    const last = s.items[1];
    expect(last?.kind === "bot" && last.versions).toEqual([]);
  });

  it("a_sent_message_marks_the_chat_busy_until_its_turn_ends", () => {
    const s = applyEvent(emptyChat, ev("chat.user", { text: "問" }));
    expect(s.running).toBe(true);
  });

  it("older_page_goes_in_front_without_repeats", () => {
    const user = (seq: number): ChatItem => ({
      kind: "user",
      attachments: [],
      memory: [],
      seq,
      at_ms: 0,
      text: `m${seq}`,
    });
    const base = {
      ...emptyChat,
      items: [user(5), user(6)],
      hasMore: true,
      nextBefore: 5,
    };
    const s = prepend(base, {
      items: [user(3), user(4), user(5)],
      queue: [],
      running: false,
      queued: false,
      has_more: false,
      next_before: null,
      last_seq: 6,
      inherited: [],
      forked_from: null,
      read_seq: 0,
    });
    expect(s.items.map((i) => i.seq)).toEqual([3, 4, 5, 6]);
    expect(s.hasMore).toBe(false);
    expect(s.nextBefore).toBeNull();
  });
});

describe("model switch note", () => {
  it("names_both_models_and_the_reason", () => {
    let s = applyEvent(emptyChat, ev("turn.started", {}, 1));
    s = applyEvent(
      s,
      ev(
        "model.switched",
        {
          from: { model: "a", label: "a・甲" },
          to: { model: "b", label: "b・乙" },
          reason: "金鑰不能用",
        },
        1,
      ),
    );
    const item = s.items.find((i) => i.kind === "bot");
    expect(item?.kind === "bot" && item.notes).toEqual([
      "改用 b・乙 繼續（a・甲：金鑰不能用）",
    ]);
  });

  // FR-mem-29
  it("the_memory_found_for_a_message_goes_onto_it", () => {
    let s = applyEvent(emptyChat, ev("chat.user", { text: "合約" }));
    const at = s.items[0]?.seq;
    s = applyEvent(
      s,
      ev("memory.carried", { seq: at, text: "x", items: [{ note_id: 3 }] }, 1),
    );
    const u = s.items[0];
    expect(u?.kind === "user" && u.memory.length).toBe(1);
  });

  // FR-mem-27
  it("what_the_tidying_wrote_is_a_margin_note_and_nothing_is_not", () => {
    let s = applyEvent(emptyChat, ev("chat.user", { text: "問" }));
    s = applyEvent(s, ev("memory.noted", { items: [] }, 1));
    expect(s.items).toHaveLength(1);
    s = applyEvent(
      s,
      ev(
        "memory.noted",
        { items: [{ note_id: 3, title: "王", action: "add" }] },
        2,
      ),
    );
    expect(s.items[1]?.kind).toBe("margin");
  });
});

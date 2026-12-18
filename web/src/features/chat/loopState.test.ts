import { describe, expect, it } from "vitest";
import type { ServerEvent } from "../../lib/api";
import type { BotItem } from "../../lib/chatTypes";
import { applyEvent, emptyChat } from "./chatState";
import { approvalOf } from "./loopState";

let seq = 0;
const ev = (kind: string, body: unknown, turn: number | null = 1) =>
  ({
    seq: ++seq,
    at_ms: 0,
    kind,
    actor: "bot",
    body,
    client_id: null,
    thread_id: 1,
    turn_id: turn,
  }) as ServerEvent;

function run(events: ServerEvent[]) {
  return events.reduce(applyEvent, emptyChat);
}

const bot = (s: ReturnType<typeof run>) => s.items[0] as BotItem;

describe("loop events", () => {
  const start = () => ev("turn.started", { model: "m" });

  it("builds the steps of a turn from tool events", () => {
    const s = run([
      start(),
      ev("tool.call", { id: "a", name: "look", args: { p: 1 } }),
      ev("tool.started", { id: "a" }),
      ev("tool.finished", {
        id: "a",
        outcome: "done",
        text: "結果",
        duration_ms: 5,
      }),
      ev("tool.call", { id: "b", name: "bad", args: {} }),
      ev("tool.finished", { id: "b", outcome: "denied", text: "被拒絕：不行" }),
    ]);
    expect(bot(s).steps?.map((x) => [x.name, x.state])).toEqual([
      ["look", "done"],
      ["bad", "denied"],
    ]);
    expect(bot(s).steps?.[0]?.result).toBe("結果");
  });

  it("shows the whole arguments of a call that was started while it was written, once its step is written", () => {
    const part = { action: "batch", steps: [{ n: 1 }] };
    const whole = { action: "batch", steps: [{ n: 1 }, { n: 2 }] };
    const early = [
      start(),
      ev("tool.call", { id: "a", name: "t", args: part, partial: true }),
      ev("tool.started", { id: "a" }),
    ];
    expect(bot(run(early)).steps?.[0]?.args).toEqual(part);
    const s = run([
      ...early,
      ev("step.model", {
        step: 1,
        text: "",
        calls: [{ id: "a", name: "t", args: whole }],
      }),
      ev("tool.finished", {
        id: "a",
        outcome: "done",
        text: "ok",
        duration_ms: 1,
      }),
    ]);
    expect(bot(s).steps?.[0]?.args).toEqual(whole);
    expect(bot(s).steps).toHaveLength(1);
  });

  it("shows the limit card until it is answered", () => {
    const paused = run([
      start(),
      ev("loop.paused", { kind: "limit", steps: 8000, limit: 8000 }),
    ]);
    expect(bot(paused).card).toEqual({
      kind: "limit",
      steps: 8000,
      limit: 8000,
    });
    const answered = [
      start(),
      ev("loop.paused", { kind: "limit", steps: 2, limit: 2 }),
      ev("loop.resolved", { kind: "limit", decision: "continue" }),
    ].reduce(applyEvent, emptyChat);
    expect(bot(answered).card).toBeNull();
  });

  it("shows the Bot's question until it is answered", () => {
    const asked = run([
      start(),
      ev("loop.paused", {
        kind: "ask",
        id: "q1",
        question: "部署到哪裡？",
        choices: ["正式機", "測試機"],
        deadline_ms: 9,
        show: "screen:1",
      }),
    ]);
    expect(bot(asked).card).toEqual({
      kind: "ask",
      id: "q1",
      question: "部署到哪裡？",
      choices: ["正式機", "測試機"],
      deadline_ms: 9,
      show: "screen:1",
    });
    const done = run([
      start(),
      ev("loop.paused", { kind: "ask", id: "q1", question: "？" }),
      ev("loop.resolved", { kind: "ask", id: "q1", decision: "answer" }),
    ]);
    expect(bot(done).card).toBeNull();
  });

  // 12-11 水哥: 「等你回答」 showed under the user's own last message with no card to answer
  it("a message the person writes closes the card the turn waited at", () => {
    const s = run([
      start(),
      ev("loop.paused", { kind: "ask", id: "q1", question: "？" }),
      ev("chat.user", { text: "我就是要你寄信", interjected: true }, null),
    ]);
    expect(bot(s).card).toBeNull();
  });

  it("reads the stuck card's methods", () => {
    const s = run([
      start(),
      ev("loop.paused", {
        kind: "stuck",
        reason: "同一個工具",
        summary: "卡在讀檔",
        tried: "三次",
        why: "沒有檔",
        methods: ["換路徑", "問人"],
        need: "檔名",
      }),
    ]);
    const card = bot(s).card;
    expect(card?.kind === "stuck" && card.methods).toEqual(["換路徑", "問人"]);
  });

  it("ends an interrupted turn with its half-done tools and closes open steps", () => {
    const s = run([
      start(),
      ev("tool.call", { id: "a", name: "shell", args: {} }),
      ev("tool.started", { id: "a" }),
      ev("turn.ended", {
        reason: "interrupted",
        usage: {},
        resume: [{ name: "shell", state: "maybe" }],
      }),
    ]);
    expect(bot(s).status).toBe("interrupted");
    expect(bot(s).resume).toEqual([{ name: "shell", state: "maybe" }]);
    expect(bot(s).steps?.[0]?.state).toBe("stopped");
    expect(s.running).toBe(false);
  });

  it("adds a summary box to the chat", () => {
    const s = run([
      start(),
      ev("context.summary", { text: "目標：測試" }, null),
    ]);
    expect(s.items[1]).toMatchObject({ kind: "summary", text: "目標：測試" });
  });
});

describe("approvalOf", () => {
  // FR-sec-15
  it("keeps the phishing warning and allow_always of the event", () => {
    const c = approvalOf({ warning: "phishing", allow_always: false });
    expect(c.warning).toBe("phishing");
    expect(c.allow_always).toBe(false);
    expect(approvalOf({}).warning).toBeNull();
  });
});

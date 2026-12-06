import { describe, expect, it } from "vitest";
import type { ServerEvent } from "../../lib/api";
import type { BotItem } from "../../lib/chatTypes";
import { applyEvent, emptyChat } from "./chatState";
import { waitingForYou } from "./stepState";

let seq = 100;
const ev = (kind: string, body: unknown, turn: number | null = 1) =>
  ({
    seq: ++seq,
    at_ms: 0,
    kind,
    actor: "gate",
    body,
    client_id: null,
    thread_id: 1,
    turn_id: turn,
  }) as ServerEvent;

const run = (events: ServerEvent[]) => events.reduce(applyEvent, emptyChat);
const bot = (s: ReturnType<typeof run>) => s.items[0] as BotItem;

const asked = {
  id: "c1",
  thread_id: 1,
  tool: "shell",
  machine: "host",
  mode: "rules",
  why: "no_rule",
  unreadable: null,
  rule: null,
  shown: "make test",
  actions: [
    { category: "command", action: "run", target: "make test", outcome: "ask" },
  ],
  drafts: [
    { category: "command", action: "run", target: "make test", machine: "*" },
  ],
  deadline_ms: 123,
};

describe("approval card events", () => {
  const start = () => ev("turn.started", { model: "m" });

  it("opens a card while the gate waits and closes it when answered", () => {
    const open = run([
      start(),
      ev("tool.call", { id: "c1", name: "shell", args: {} }),
      ev("gate.asked", asked),
    ]);
    const card = bot(open).card;
    expect(card?.kind).toBe("approve");
    expect(card?.kind === "approve" && card.shown).toBe("make test");
    expect(card?.kind === "approve" && card.drafts[0]?.target).toBe(
      "make test",
    );
    expect(waitingForYou(open.items)).toBe(true);
    expect(bot(open).steps?.[0]?.state).toBe("waiting");

    const done = [
      start(),
      ev("tool.call", { id: "c1", name: "shell", args: {} }),
      ev("gate.asked", asked),
      ev("gate.answered", { id: "c1", choice: "allow_once" }),
    ];
    const s = run(done);
    expect(bot(s).card).toBeNull();
    expect(bot(s).steps?.[0]?.decision).toBe("allow_once");
  });

  it("does not take away a step-limit card when an answer arrives", () => {
    const s = run([
      start(),
      ev("loop.paused", { kind: "limit", steps: 1, limit: 1 }),
      ev("gate.answered", { id: "x", choice: "timeout" }),
    ]);
    expect(bot(s).card?.kind).toBe("limit");
  });

  it("a turn that ends closes the card", () => {
    const s = run([
      start(),
      ev("gate.asked", asked),
      ev("turn.ended", { reason: "stopped", usage: {} }),
    ]);
    expect(bot(s).card).toBeNull();
  });
});

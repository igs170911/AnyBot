import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import type { ServerEvent } from "../../lib/api";
import { setMentionBots } from "../../lib/mentions";
import { applyEvent, emptyChat } from "./chatState";
import { UserRow } from "./UserRow";

afterEach(() => {
  cleanup();
  act(() => setMentionBots([], []));
  window.location.hash = "";
});

const event = (kind: string, body: object, seq: number): ServerEvent => ({
  seq,
  at_ms: 0,
  kind,
  actor: "bot",
  body,
  client_id: null,
  bot_id: 5,
  thread_id: 41,
  turn_id: null,
});

describe("a question another Bot asked", () => {
  // FR-ask-3
  it("starts_with_the_asking_bot_as_a_tag_that_goes_back_to_its_conversation", () => {
    act(() => setMentionBots([{ id: 3, name: "甲" }], []));
    const asked = { bot_id: 3, name: "甲", thread_id: 9, turn_id: 2 };
    render(<UserRow text="一加一？" askedBy={asked} seq={1} noReply={false} />);
    expect(screen.getByText("一加一？")).toBeTruthy();
    fireEvent.click(screen.getByText("@甲"));
    expect(window.location.hash).toBe("#/chat/3/9");
  });

  it("is_grey_when_the_asking_bot_was_deleted", () => {
    const asked = { bot_id: 3, name: "甲", thread_id: 9, turn_id: 2 };
    render(<UserRow text="問" askedBy={asked} seq={1} noReply={false} />);
    expect(screen.getByText("@甲").className).toContain("gone");
  });

  it("a_live_message_keeps_who_asked", () => {
    const asked = {
      bot_id: 3,
      name: "甲",
      thread_id: 9,
      turn_id: 2,
      chain: [3],
    };
    const s = applyEvent(
      emptyChat,
      event("chat.user", { text: "問", asked_by: asked }, 1),
    );
    const item = s.items[0];
    expect(item?.kind === "user" && item.asked_by?.thread_id).toBe(9);
  });

  it("a_step_shows_its_link_from_the_progress_event_while_it_waits", () => {
    let s = applyEvent(emptyChat, event("chat.user", { text: "問" }, 1));
    s = applyEvent(s, { ...event("turn.started", {}, 2), turn_id: 1 });
    const call = {
      id: "a1",
      name: "ask_bot",
      args: { bot: "乙", question: "q" },
    };
    s = applyEvent(s, { ...event("tool.call", call, 3), turn_id: 1 });
    const detail = { kind: "asked_bot", bot_id: 5, thread_id: 41 };
    s = applyEvent(s, {
      ...event("tool.progress", { id: "a1", text: "", detail }, 4),
      turn_id: 1,
    });
    const bot = s.items.find((i) => i.kind === "bot");
    expect(bot?.kind === "bot" && bot.steps?.[0]?.detail).toEqual(detail);
  });
});

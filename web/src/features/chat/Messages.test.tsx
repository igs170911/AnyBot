import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../i18n";
import type { ChatItem } from "../../lib/api";
import { botItem, userItem } from "../../lib/chatKit.testutil";
import type { MemoryUse } from "../../lib/chatTypes";
import { Messages } from "./Messages";

afterEach(cleanup);

const used = {
  chunk_id: 1,
  note_id: 2,
  title: "人設",
  heading: "人設",
  text: "喜歡貓",
  place: 1,
  score: 1,
} as unknown as MemoryUse;

/** A message that came with the memory above. */
const withMemory = (seq: number): ChatItem =>
  ({ ...userItem(seq, "q"), memory: [used] }) as unknown as ChatItem;

const notice = (seq: number, text: string): ChatItem => ({
  kind: "notice",
  seq,
  at_ms: 0,
  text,
});

const show = (items: ChatItem[]) =>
  render(<Messages items={items} pending={[]} onRetry={() => {}} />);

describe("how an answer came about", () => {
  it("folds_the_memory_used_and_the_notices_after_it_into_one_see_how", () => {
    show([withMemory(1), botItem(2, "a"), notice(3, "Cursor stopped")]);
    expect(screen.queryByText(t("memory.used", { n: 1 }))).toBeNull();
    expect(screen.queryByText("Cursor stopped")).toBeNull();
    expect(screen.getAllByText(t("chat.stepsLine.view"))).toHaveLength(1);
    fireEvent.click(screen.getByText(t("chat.stepsLine.view")));
    expect(screen.getByText(t("memory.used", { n: 1 }))).toBeTruthy();
    expect(screen.getByText("Cursor stopped")).toBeTruthy();
  });

  it("keeps_a_notice_that_says_where_to_turn_something_on_in_the_chat", () => {
    const text = `@i18n:${JSON.stringify({ code: "agent_sandbox_blocked", params: { name: "Codex" } })}`;
    show([userItem(1, "q"), botItem(2, "a"), notice(3, text)]);
    expect(
      screen.getByText(t("err.agent_sandbox_blocked", { name: "Codex" })),
    ).toBeTruthy();
  });

  it("keeps_the_memory_under_a_message_nobody_answered_yet", () => {
    show([withMemory(1)]);
    expect(screen.getByText(t("memory.used", { n: 1 }))).toBeTruthy();
  });
});

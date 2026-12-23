import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../i18n";
import type { ChatItem } from "../../lib/api";
import { botItem, userItem } from "../../lib/chatKit.testutil";
import type { MemoryUse } from "../../lib/chatTypes";
import { codedText } from "../../lib/codedText";
import { Messages } from "./Messages";
import type { MessageOps } from "./messageOps";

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

describe("a message without a reply", () => {
  const ops = { idle: true, service: () => "" } as unknown as MessageOps;
  const open = (items: ChatItem[]) =>
    render(
      <Messages items={items} pending={[]} onRetry={() => {}} ops={ops} />,
    );

  it("says_so_only_when_no_turn_read_it", () => {
    open([userItem(1, "q"), botItem(2, "a"), userItem(3, "later")]);
    expect(screen.getByText(t("chat.msg.noReply"))).toBeTruthy();
  });

  it("what_was_said_while_the_turn_worked_is_not_one", () => {
    const said = { ...userItem(3, "first one"), interjected: true } as ChatItem;
    open([userItem(1, "q"), botItem(2, "a"), said]);
    expect(screen.queryByText(t("chat.msg.noReply"))).toBeNull();
  });
});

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

  it.each([
    ["agent_acted_unasked", { name: "Claude Code" }],
    ["agent_acted_unasked_what", { name: "Claude Code", what: "rm -rf" }],
    [
      "agent_step_blocked",
      {
        what: "send_file",
        why: '@i18n:{"code":"agent_block_rule","params":{}}',
      },
    ],
  ])("keeps_the_%s_notice_after_an_answer_in_the_chat", (code, params) => {
    const text = `@i18n:${JSON.stringify({ code, params })}`;
    show([userItem(1, "q"), botItem(2, "a"), notice(3, text)]);
    expect(screen.queryByText(t("chat.stepsLine.view"))).toBeNull();
    expect(screen.getByText(codedText(text))).toBeTruthy();
    expect(codedText(text)).not.toContain("{");
  });

  it("folds_a_learned_skill_a_memory_note_and_a_summary_so_the_chat_stays_clean", () => {
    const note = (action: string, title: string) => ({
      action,
      note_id: 7,
      title,
      text: "",
      before: 1,
      version: 2,
    });
    const margin = (seq: number, n: unknown): ChatItem =>
      ({ kind: "margin", seq, at_ms: 0, items: [n] }) as unknown as ChatItem;
    const summary = {
      kind: "summary",
      seq: 4,
      at_ms: 0,
      text: "earlier talk",
    } as unknown as ChatItem;
    const skill = t("skills.learned.updated", { name: "Bio", n: 2 });
    const memory = t("memory.margin.appended", { title: "Me" });
    show([
      userItem(1, "q"),
      botItem(2, "a"),
      margin(3, note("skill", "Bio")),
      summary,
      // what comes after a summary still belongs to the same answer
      margin(5, note("append", "Me")),
    ]);
    expect(screen.queryByText(skill)).toBeNull();
    expect(screen.queryByText(memory)).toBeNull();
    expect(screen.queryByText(t("chat.msg.summary"))).toBeNull();
    fireEvent.click(screen.getByText(t("chat.stepsLine.view")));
    expect(screen.getByText(skill)).toBeTruthy();
    expect(screen.getByText(memory)).toBeTruthy();
    expect(screen.getByText(t("chat.msg.summary"))).toBeTruthy();
  });

  it("keeps_the_memory_under_a_message_nobody_answered_yet", () => {
    show([withMemory(1)]);
    expect(screen.getByText(t("memory.used", { n: 1 }))).toBeTruthy();
  });
});

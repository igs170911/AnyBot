import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { ChatItem } from "../../lib/api";
import { botItem, stubBrowser, userItem } from "../../lib/chatKit.testutil";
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

describe("putting the files back to a message", () => {
  let restore = () => {};
  beforeEach(() => {
    restore = stubBrowser();
  });
  afterEach(() => restore());

  const menu = (item: ChatItem, onRewind?: MessageOps["onRewind"]) => {
    const ops = {
      idle: true,
      service: () => "",
      onRewind,
    } as unknown as MessageOps;
    render(
      <Messages
        items={[item, botItem(9, "a")]}
        pending={[]}
        onRetry={() => {}}
        ops={ops}
      />,
    );
    fireEvent.click(screen.getAllByLabelText(t("chat.msg.moreOptions"))[0]);
    return screen.queryByRole("menuitem", { name: t("changes.rewind") });
  };

  it("is_offered_in_a_project_for_the_message_that_began_a_turn", () => {
    const back = vi.fn();
    fireEvent.click(menu(userItem(4, "fix it"), back) as HTMLElement);
    expect(back).toHaveBeenCalledWith(4, "fix it");
  });

  it("not_without_a_project_nor_for_what_was_said_while_a_turn_worked", () => {
    expect(menu(userItem(4, "fix it"))).toBeNull();
    cleanup();
    const said = { ...userItem(4, "also"), interjected: true } as ChatItem;
    expect(menu(said, vi.fn())).toBeNull();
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

  it("says_when_it_tries_again_only_while_the_last_answer_is_the_failed_one", () => {
    const again = (seq: number, n: string) =>
      notice(
        seq,
        `@i18n:${JSON.stringify({ code: "follow_retry", params: { min: "5", n } })}`,
      );
    const line = (n: string) =>
      screen.queryByText(t("err.follow_retry", { min: "5", n }));
    const failed = { ...botItem(2, ""), status: "failed" } as ChatItem;
    show([userItem(1, "q"), failed, again(3, "1"), again(4, "2")]);
    expect(line("1")).toBeNull();
    expect(line("2")).toBeTruthy();
    cleanup();
    show([userItem(1, "q"), botItem(2, "done"), again(3, "1")]);
    expect(line("1")).toBeNull();
    cleanup();
    show([userItem(1, "q"), failed, again(3, "1"), botItem(4, "done")]);
    expect(line("1")).toBeNull();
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

  it.each(["project_rewound", "project_rewind_undone"])(
    "keeps_%s_in_the_chat_the_answers_above_no_longer_fit_the_files",
    (code) => {
      const text = `@i18n:${JSON.stringify({ code, params: { n: "2" } })}`;
      show([userItem(1, "q"), botItem(2, "a"), notice(3, text)]);
      expect(screen.getByText(codedText(text))).toBeTruthy();
    },
  );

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

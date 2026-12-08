import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { stubBrowser } from "../../lib/chatKit.testutil";
import type { StepLine } from "../../lib/chatTypes";
import { setMentionBots } from "../../lib/mentions";
import { AskedLine } from "./AskedLine";
import { Composer } from "./Composer";

let restore = () => {};
beforeEach(() => {
  restore = stubBrowser();
});
afterEach(() => {
  cleanup();
  restore();
  act(() => setMentionBots([], []));
  window.location.hash = "";
  vi.unstubAllGlobals();
});

function Host(props: { askable?: { id: number; name: string }[] }) {
  const [text, setText] = useState("");
  return (
    <Composer
      botName="Ada"
      botId={1}
      running={false}
      text={text}
      setText={setText}
      clearDraft={() => {}}
      lastText=""
      onSend={() => {}}
      onStop={() => {}}
      {...props}
    />
  );
}
const box = () =>
  screen.getByLabelText(t("chat.composer.label")) as HTMLTextAreaElement;

describe("@ in a one-to-one chat", () => {
  it("lists_the_bots_that_can_be_asked_and_picking_one_writes_its_name", () => {
    render(<Host askable={[{ id: 2, name: "Bea" }]} />);
    fireEvent.change(box(), { target: { value: "@B" } });
    const list = screen.getByLabelText(t("chat.composer.askable"));
    expect(list.querySelectorAll("button")).toHaveLength(1);
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(box().value).toContain("@Bea ");
  });

  it("without_other_bots_an_at_sign_is_just_text", () => {
    render(<Host askable={[]} />);
    fireEvent.change(box(), { target: { value: "@" } });
    expect(screen.queryByLabelText(t("chat.composer.askable"))).toBeNull();
  });
});

describe("the line under an answer", () => {
  const step = (id: string, seq?: number) =>
    ({
      id,
      args: { bot: "Bea" },
      detail: { kind: "asked_bot", bot_id: 2, thread_id: 7, seq },
    }) as unknown as StepLine;

  it("names_each_asked_bot_and_opens_the_question_in_their_conversation", () => {
    act(() => setMentionBots([{ id: 2, name: "Bea" }], []));
    render(<AskedLine steps={[step("a", 31)]} />);
    fireEvent.click(screen.getByText("@Bea"));
    expect(window.location.hash).toBe("#/chat/2/7/31");
  });

  it("shows_nothing_when_nothing_was_asked", () => {
    const { container } = render(<AskedLine steps={[]} />);
    expect(container.textContent).toBe("");
  });
});

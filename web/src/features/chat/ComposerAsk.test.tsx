import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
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

type Props = Partial<React.ComponentProps<typeof Composer>>;
function Host(props: Props) {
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

  it("what_is_typed_right_after_picking_a_name_stays_in_order", async () => {
    render(<Host askable={[{ id: 2, name: "Bea" }]} />);
    fireEvent.change(box(), { target: { value: "@B" } });
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(box().selectionStart).toBe(5);
    expect(document.activeElement).toBe(box());
    // a quick hand types before the next frame: the caret stays behind what was typed
    fireEvent.change(box(), { target: { value: "@Bea 幫" } });
    await new Promise((done) => requestAnimationFrame(done));
    expect(box().selectionStart).toBe(6);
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

/** Emptied after a send, like the real draft. */
function Emptied() {
  const [text, setText] = useState("");
  return (
    <Host
      running
      text={text}
      setText={setText}
      clearDraft={() => setText("")}
      onAnswer={async () => false}
    />
  );
}

describe("the Bot waits for an answer", () => {
  const answer = () =>
    screen.queryByRole("button", { name: t("chat.composer.answer") });

  it("the_chat_box_is_the_answer_and_its_button_says_so", async () => {
    const onAnswer = vi.fn(async () => true);
    const onSend = vi.fn();
    render(<Host running onAnswer={onAnswer} onSend={onSend} />);
    expect(box().placeholder).toBe(
      t("chat.composer.answerTo", { name: "Ada" }),
    );
    expect(answer()).toBeNull();
    fireEvent.change(box(), { target: { value: "Friday" } });
    // one way to send it: no 「插話」, no arrow with more ways
    expect(
      screen.queryByRole("button", { name: t("chat.composer.interject") }),
    ).toBeNull();
    fireEvent.click(answer() as HTMLElement);
    expect(onAnswer).toHaveBeenCalledWith("Friday");
    expect(onSend).not.toHaveBeenCalled();
  });

  it("enter_answers_too", () => {
    const onAnswer = vi.fn(async () => true);
    render(<Host running onAnswer={onAnswer} />);
    fireEvent.change(box(), { target: { value: "Friday" } });
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(onAnswer).toHaveBeenCalledWith("Friday");
  });

  it("an_answer_that_did_not_get_there_comes_back_into_the_box", async () => {
    render(<Emptied />);
    fireEvent.change(box(), { target: { value: "Friday" } });
    fireEvent.click(answer() as HTMLElement);
    expect(box().value).toBe("");
    await waitFor(() => expect(box().value).toBe("Friday"));
  });

  it("does_not_clear_the_saved_draft_until_onAnswer_succeeds", async () => {
    let finish!: (ok: boolean) => void;
    const onAnswer = vi.fn(
      () =>
        new Promise<boolean>((resolve) => {
          finish = resolve;
        }),
    );
    const clearDraft = vi.fn();
    render(<Host running onAnswer={onAnswer} clearDraft={clearDraft} />);
    fireEvent.change(box(), { target: { value: "Friday" } });
    fireEvent.click(answer() as HTMLElement);
    expect(box().value).toBe("");
    expect(clearDraft).not.toHaveBeenCalled();

    await act(async () => {
      finish(false);
    });
    expect(clearDraft).not.toHaveBeenCalled();
    expect(box().value).toBe("Friday");

    fireEvent.click(answer() as HTMLElement);
    expect(clearDraft).not.toHaveBeenCalled();
    await act(async () => {
      finish(true);
    });
    expect(clearDraft).toHaveBeenCalledTimes(1);
  });

  it("a_command_is_still_a_command", () => {
    const onAnswer = vi.fn(async () => true);
    const onSend = vi.fn();
    render(<Host running onAnswer={onAnswer} onSend={onSend} />);
    fireEvent.change(box(), { target: { value: "/goal ship it" } });
    expect(answer()).toBeNull();
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(onAnswer).not.toHaveBeenCalled();
    expect(onSend).toHaveBeenCalledWith("/goal ship it", "now", []);
  });
});

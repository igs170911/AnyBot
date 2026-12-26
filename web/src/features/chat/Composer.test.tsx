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
import { mkBot, stubBrowser } from "../../lib/chatKit.testutil";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { Composer } from "./Composer";

let restore = () => {};
beforeEach(() => {
  restore = stubBrowser();
});
afterEach(() => {
  cleanup();
  restore();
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
function setup(props: Props = {}) {
  const onSend = vi.fn();
  const onStop = vi.fn();
  const clearDraft = vi.fn();
  render(<Host {...{ onSend, onStop, clearDraft, ...props }} />);
  return { onSend, onStop, clearDraft };
}
const box = () =>
  screen.getByLabelText(t("chat.composer.label")) as HTMLTextAreaElement;
const type = (v: string) => fireEvent.change(box(), { target: { value: v } });
const file = (name: string, type = "text/plain", size = 3) => {
  const f = new File(["abc"], name, { type });
  Object.defineProperty(f, "size", { value: size });
  return f;
};
const info = (id: string, name: string, image = false) => ({
  id,
  name,
  bytes: 3,
  image,
  mime: "",
});

describe("Composer keys", () => {
  it("enter_sends_trimmed_text_and_clears", () => {
    const { onSend, clearDraft } = setup();
    type("  hi  ");
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(onSend).toHaveBeenCalledWith("hi", "queue", []);
    expect(clearDraft).toHaveBeenCalled();
  });

  it("shift_enter_does_not_send_and_empty_text_never_sends", () => {
    const { onSend } = setup();
    fireEvent.keyDown(box(), { key: "Enter" });
    type("x");
    fireEvent.keyDown(box(), { key: "Enter", shiftKey: true });
    expect(onSend).not.toHaveBeenCalled();
  });

  it("the_enter_that_confirms_a_chinese_word_does_not_send", () => {
    const { onSend } = setup();
    type("你好");
    // Safari / the Mac app: the composition has ended, but the key still carries keyCode 229
    fireEvent.keyDown(box(), { key: "Enter", keyCode: 229 });
    fireEvent.keyDown(box(), { key: "Enter", isComposing: true });
    expect(onSend).not.toHaveBeenCalled();
    fireEvent.keyDown(box(), { key: "Enter", keyCode: 13 });
    expect(onSend).toHaveBeenCalledWith("你好", "queue", []);
  });

  // while the Bot works Enter cuts in at once; Ctrl+Enter waits for the turn
  it("enter_interjects_while_running_and_ctrl_enter_waits", () => {
    const { onSend } = setup({ running: true });
    type("now");
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(onSend).toHaveBeenLastCalledWith("now", "now", []);
    type("later");
    fireEvent.keyDown(box(), { key: "Enter", ctrlKey: true });
    expect(onSend).toHaveBeenLastCalledWith("later", "queue", []);
  });

  it("up_arrow_in_an_empty_box_brings_back_the_last_message", () => {
    setup({ lastText: "previous" });
    fireEvent.keyDown(box(), { key: "ArrowUp" });
    expect(box().value).toBe("previous");
  });

  it("send_button_is_disabled_until_there_is_text", () => {
    const { onSend } = setup();
    const send = screen.getByLabelText(
      t("chat.composer.send"),
    ) as HTMLButtonElement;
    expect(send.disabled).toBe(true);
    type("go");
    expect(send.disabled).toBe(false);
    fireEvent.click(send);
    expect(onSend).toHaveBeenCalledWith("go", "queue", []);
  });

  it("running_shows_stop_and_a_split_button_when_there_is_text", () => {
    const { onStop, onSend } = setup({ running: true });
    expect(screen.queryByLabelText(t("chat.composer.moreWays"))).toBeNull();
    type("more");
    fireEvent.click(screen.getByLabelText(t("chat.composer.moreWays")));
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("chat.composer.afterTurn") }),
    );
    expect(onSend).toHaveBeenCalledWith("more", "queue", []);
    fireEvent.click(screen.getByLabelText(t("chat.composer.stop")));
    expect(onStop).toHaveBeenCalled();
  });
});

describe("Composer reply", () => {
  it("a_quote_shows_a_bar_that_prefixes_the_send_and_escape_drops_it", () => {
    const { onSend } = setup({ quote: { text: "orig", who: "Ada" } });
    expect(screen.getByText(t("chat.reply.to", { who: "Ada" }))).not.toBeNull();
    type("re");
    fireEvent.keyDown(box(), { key: "Enter" });
    const sent = onSend.mock.calls[0][0] as string;
    expect(sent).toContain("orig");
    expect(sent.endsWith("re")).toBe(true);
    expect(screen.queryByText(t("chat.reply.to", { who: "Ada" }))).toBeNull();
  });

  it("escape_and_the_x_button_cancel_the_reply", () => {
    setup({ quote: { text: "orig", who: "Ada" } });
    fireEvent.keyDown(box(), { key: "Escape" });
    expect(screen.queryByLabelText(t("chat.reply.cancel"))).toBeNull();
  });

  it("x_cancels_the_reply", () => {
    setup({ quote: { text: "orig", who: "Ada" } });
    fireEvent.click(screen.getByLabelText(t("chat.reply.cancel")));
    expect(screen.queryByText(t("chat.reply.to", { who: "Ada" }))).toBeNull();
  });
});

describe("Composer group mentions", () => {
  const group = () => {
    const members = [
      mkBot({ id: 2, name: "Bea" }),
      mkBot({ id: 3, name: "Bob" }),
    ];
    return { chat: mkBot({ id: 9, kind: "group", name: "G" }), members };
  };

  it("at_sign_lists_members_and_arrows_plus_enter_pick_one", () => {
    const { onSend } = setup({ group: group() });
    fireEvent.change(box(), { target: { value: "@B", selectionStart: 2 } });
    box().setSelectionRange(2, 2);
    fireEvent.change(box(), { target: { value: "@B" } });
    const list = screen.getByLabelText(t("chat.composer.members"));
    expect(list.querySelectorAll("button")).toHaveLength(2);
    fireEvent.keyDown(box(), { key: "ArrowDown" });
    fireEvent.keyDown(box(), { key: "ArrowUp" });
    fireEvent.keyDown(box(), { key: "ArrowDown" });
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(box().value).toContain("Bob");
    expect(onSend).not.toHaveBeenCalled();
  });

  it("escape_closes_the_list_and_mouse_picks_a_member", () => {
    setup({ group: group() });
    fireEvent.change(box(), { target: { value: "@B" } });
    fireEvent.keyDown(box(), { key: "Escape" });
    expect(screen.queryByLabelText(t("chat.composer.members"))).toBeNull();
    fireEvent.change(box(), { target: { value: "@Be" } });
    fireEvent.mouseDown(screen.getByRole("button", { name: "Bea" }));
    expect(box().value).toContain("Bea");
  });

  it("sending_with_the_button_closes_the_name_list_so_the_next_enter_picks_nobody", () => {
    const { onSend } = setup({ group: group() });
    type("@Bob");
    expect(screen.getByLabelText(t("chat.composer.members"))).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: t("chat.composer.send") }),
    );
    expect(onSend).toHaveBeenCalledWith("@Bob", "queue", []);
    expect(screen.queryByLabelText(t("chat.composer.members"))).toBeNull();
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(box().value).not.toContain("@Bob ");
  });

  it("plus_menu_names_the_members_and_links_to_settings", () => {
    setup({ group: group() });
    fireEvent.click(screen.getByLabelText(t("chat.composer.more")));
    const link = screen.getByRole("menuitem");
    expect(link.getAttribute("href")).toBe("#/manage/bot/9");
    expect(link.textContent).toContain("Bea");
    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole("menuitem")).toBeNull();
  });
});

describe("Composer files", () => {
  it("an_uploaded_file_shows_as_a_chip_and_goes_with_the_message", async () => {
    const api = fakeApi({ "POST /attachments": info("f1", "notes.txt") });
    const { onSend } = setup();
    fireEvent.change(screen.getByTestId("file-input"), {
      target: { files: [file("notes.txt")] },
    });
    await screen.findByText("notes.txt");
    expect(api.called("POST /attachments")[0].url.search).toContain(
      "name=notes.txt",
    );
    expect(api.called("POST /attachments")[0].url.search).toContain("bot=1");
    fireEvent.click(screen.getByLabelText(t("chat.composer.send")));
    expect(onSend).toHaveBeenCalledWith("", "queue", [info("f1", "notes.txt")]);
    expect(screen.queryByText("notes.txt")).toBeNull();
  });

  it("a_chip_can_be_removed_before_sending", async () => {
    fakeApi({ "POST /attachments": info("f1", "gone.txt") });
    setup();
    fireEvent.change(screen.getByTestId("file-input"), {
      target: { files: [file("gone.txt")] },
    });
    await screen.findByText("gone.txt");
    fireEvent.click(
      screen.getByLabelText(t("chat.files.remove", { name: "gone.txt" })),
    );
    expect(screen.queryByText("gone.txt")).toBeNull();
  });

  it("a_too_big_file_is_refused_without_uploading", () => {
    const api = fakeApi({});
    setup();
    fireEvent.change(screen.getByTestId("file-input"), {
      target: { files: [file("huge.bin", "", 60 * 1024 * 1024)] },
    });
    expect(screen.getByRole("alert").textContent).toBe(
      t("chat.files.tooBig", { name: "huge.bin" }),
    );
    expect(api.calls).toHaveLength(0);
  });

  it("a_failed_upload_shows_the_reason_and_a_network_failure_a_generic_line", async () => {
    fakeApi({ "POST /attachments": () => reply(500, { error: "disk full" }) });
    setup();
    fireEvent.change(screen.getByTestId("file-input"), {
      target: { files: [file("a.txt")] },
    });
    await screen.findByRole("alert");
    vi.stubGlobal("fetch", () => Promise.reject(new Error("x")));
    fireEvent.change(screen.getByTestId("file-input"), {
      target: { files: [file("b.txt")] },
    });
    await waitFor(() =>
      expect(screen.getByRole("alert").textContent).not.toBe(""),
    );
  });

  it("pasting_a_picture_uploads_it_with_a_generated_name", async () => {
    const api = fakeApi({
      "POST /attachments": info("p1", "pasted.png", true),
    });
    setup();
    const pic = file("image.png", "image/png");
    const clip = (files: File[], text = "") => ({
      clipboardData: { files, getData: () => text },
    });
    // cells copied from a sheet carry text and a picture: the text is pasted, nothing uploads
    fireEvent.paste(box(), clip([pic], "a\tb"));
    expect(api.called("POST /attachments")).toHaveLength(0);
    fireEvent.paste(box(), clip([pic]));
    await screen.findByAltText("pasted.png");
    expect(api.called("POST /attachments")[0].url.search).toContain("name=");
    fireEvent.paste(box(), clip([file("a.txt")]));
    expect(api.called("POST /attachments")).toHaveLength(1);
  });

  it("dragging_files_over_the_window_shows_a_cover_and_dropping_uploads", async () => {
    const api = fakeApi({ "POST /attachments": info("d1", "dropped.txt") });
    setup();
    const drag = (type: string, files: File[] = []) => {
      const e = new Event(type, { bubbles: true, cancelable: true });
      Object.defineProperty(e, "dataTransfer", {
        value: { types: ["Files"], files },
      });
      act(() => {
        window.dispatchEvent(e);
      });
    };
    drag("dragenter");
    drag("dragover");
    expect(screen.getByText(t("chat.files.dropHere"))).not.toBeNull();
    drag("dragleave");
    expect(screen.queryByText(t("chat.files.dropHere"))).toBeNull();
    drag("dragenter");
    drag("drop", [file("dropped.txt")]);
    await screen.findByText("dropped.txt");
    expect(api.called("POST /attachments")).toHaveLength(1);
  });
});

describe("Composer 「/」 menu", () => {
  const skills = [
    { id: 1, name: "xlsx", description: "做表", hint: "[file]" },
    { id: 2, name: "pdf", description: "PDF", hint: "" },
  ];

  // FR-chat-6
  it("a_slash_lists_the_skills_and_picking_one_writes_slash_name_and_a_space", async () => {
    fakeApi({ "GET /bots/1/skills": { skills } });
    setup();
    type("/");
    const list = await screen.findByRole("list", {
      name: t("skills.slash.label"),
    });
    expect(list.textContent).toContain("xlsx");
    expect(list.textContent).toContain("[file]");
    type("/x");
    await waitFor(() => expect(list.textContent).not.toContain("pdf"));
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(box().value).toBe("/xlsx ");
    expect(
      screen.queryByRole("list", { name: t("skills.slash.label") }),
    ).toBeNull();
  });

  it("the_commands_of_the_external_agent_come_after_the_skills_and_say_whose_they_are", async () => {
    fakeApi({
      "GET /bots/1/skills": { skills },
      "GET /threads/7/agent-commands": {
        agent: "Claude Code",
        commands: [
          { name: "init", description: "Write a CLAUDE.md", hint: "" },
          { name: "xlsx", description: "the agent's own", hint: "" },
        ],
      },
    });
    const { onSend } = setup({ threadId: 7 });
    type("/");
    const row = await screen.findByRole("button", { name: /init/ });
    expect(row.textContent).toContain("Claude Code");
    expect(screen.getAllByRole("button", { name: /xlsx/ })).toHaveLength(1);
    type("/in");
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(box().value).toBe("/init ");
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(onSend).toHaveBeenCalledWith("/init", "queue", []);
  });

  it("escape_closes_it_and_a_space_ends_it", async () => {
    fakeApi({ "GET /bots/1/skills": { skills } });
    const { onSend } = setup();
    type("/");
    await screen.findByRole("list", { name: t("skills.slash.label") });
    fireEvent.keyDown(box(), { key: "Escape" });
    expect(
      screen.queryByRole("list", { name: t("skills.slash.label") }),
    ).toBeNull();
    type("/xlsx 把這份轉成表格");
    expect(
      screen.queryByRole("list", { name: t("skills.slash.label") }),
    ).toBeNull();
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(onSend).toHaveBeenCalledWith("/xlsx 把這份轉成表格", "queue", []);
  });
});

describe("Composer /btw", () => {
  const enter = () => fireEvent.keyDown(box(), { key: "Enter" });

  it("asks_beside_the_chat_and_sends_no_message", () => {
    const onAside = vi.fn(() => true);
    const { onSend, clearDraft } = setup({ onAside, running: true });
    type("/btw 做到哪了？");
    enter();
    expect(onAside).toHaveBeenCalledWith("做到哪了？");
    expect(onSend).not.toHaveBeenCalled();
    expect(clearDraft).toHaveBeenCalledTimes(1);
  });

  it("keeps_the_text_without_a_question_or_when_it_cannot_ask_yet", () => {
    const onAside = vi.fn(() => false);
    const { onSend, clearDraft } = setup({ onAside });
    type("/btw");
    enter();
    expect(onAside).not.toHaveBeenCalled();
    type("/btw 在嗎");
    enter();
    expect(onAside).toHaveBeenCalledTimes(1);
    expect(onSend).not.toHaveBeenCalled();
    expect(clearDraft).not.toHaveBeenCalled();
  });

  it("takes_the_quoted_message_along", () => {
    const onAside = vi.fn(() => true);
    setup({ onAside, quote: { text: "首頁改好了", who: "Ada" } });
    type("/btw 什麼意思？");
    enter();
    expect(onAside).toHaveBeenCalledWith("什麼意思？\n\n> 首頁改好了");
  });
});

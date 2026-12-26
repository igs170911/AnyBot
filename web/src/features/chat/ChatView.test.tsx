import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import {
  botItem,
  mkBot,
  mkPage,
  push,
  stubBrowser,
  userItem,
} from "../../lib/chatKit.testutil";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { fillIn } from "../../lib/fillIn";
import { ChatView } from "./ChatView";
import { resetOutbox } from "./outbox";

vi.mock("../../lib/eventStream", async (orig) =>
  (await import("../../lib/chatKit.testutil")).streamMock(await orig()),
);

let restore = () => {};
beforeEach(() => {
  restore = stubBrowser();
  window.location.hash = "";
});
afterEach(() => {
  cleanup();
  resetOutbox();
  restore();
  vi.unstubAllGlobals();
});

const routes = (page = mkPage()) => ({
  "GET /threads/:id/messages": page,
  "POST /threads/:id/viewed": { ok: true },
  "POST /threads/:id/read": { ok: true },
  "GET /threads/:id/draft": { text: "" },
  "PUT /threads/:id/draft": { ok: true },
  "GET /providers": { providers: [] },
  "GET /bots/:id": {
    ...mkBot(),
    threads: 1,
    models: { main: null, fallbacks: [] },
  },
  "GET /bot-templates": { templates: [] },
  "GET /threads/:id/context": {
    tokens: 10,
    window: 100,
    percent: 10,
    start_pct: 70,
    stop_pct: 90,
    full_pct: 90,
    own: false,
    summarized: false,
  },
});

const ready = async (page = mkPage(), bot = mkBot()) => {
  const api = fakeApi(routes(page));
  render(<ChatView bot={bot} threadId={1} />);
  await waitFor(() =>
    expect(api.called("POST /threads/:id/viewed")).toHaveLength(1),
  );
  return api;
};
const box = () => screen.getByLabelText(t("chat.composer.label"));

describe("ChatView", () => {
  it("shows_history_and_marks_it_read_once_settled", async () => {
    const api = await ready(
      mkPage({
        items: [userItem(1, "hello there"), botItem(2, "general kenobi")],
        last_seq: 2,
      }),
    );
    expect(screen.getByText("hello there")).not.toBeNull();
    expect(screen.getByText("general kenobi")).not.toBeNull();
    await waitFor(() =>
      expect(api.called("POST /threads/:id/read")[0]?.body).toEqual({ seq: 2 }),
    );
  });

  it("empty_thread_offers_suggestions_that_send_when_clicked", async () => {
    const api = fakeApi({
      ...routes(),
      "POST /threads/:id/messages": { seq: 1, queued: false, duplicate: false },
    });
    render(<ChatView bot={mkBot()} threadId={1} />);
    await screen.findByText(t("chat.hello", { name: "Ada" }));
    // which ones to offer is known once the conversation is read
    const chips = await waitFor(() => {
      const all =
        document.querySelectorAll<HTMLButtonElement>(".send-chips button");
      expect(all.length).toBeGreaterThan(0);
      return all;
    });
    const text = chips[0].textContent;
    fireEvent.click(chips[0]);
    await waitFor(() =>
      expect(api.called("POST /threads/:id/messages")).toHaveLength(1),
    );
    expect(api.called("POST /threads/:id/messages")[0].body).toMatchObject({
      text,
      mode: "queue",
    });
  });

  it("a_suggestion_that_needs_a_word_goes_in_the_box_not_out", async () => {
    const api = fakeApi(routes());
    render(<ChatView bot={mkBot()} threadId={1} />);
    const idea = fillIn(t("chat.suggest.d2"));
    fireEvent.click(await screen.findByRole("button", { name: idea.label }));
    const box =
      document.querySelector<HTMLTextAreaElement>(".composer textarea");
    await waitFor(() => expect(document.activeElement).toBe(box));
    expect(box?.value).toBe(idea.text);
    expect([box?.selectionStart, box?.selectionEnd]).toEqual([
      idea.select?.from,
      idea.select?.to,
    ]);
    expect(api.called("POST /threads/:id/messages")).toHaveLength(0);
  });

  it("typing_and_pressing_enter_sends_and_shows_the_pending_bubble", async () => {
    const api = await ready();
    api.on("POST /threads/:id/messages", {
      seq: 3,
      queued: false,
      duplicate: false,
    });
    fireEvent.change(box(), { target: { value: "ping" } });
    fireEvent.keyDown(box(), { key: "Enter" });
    await waitFor(() =>
      expect(api.called("POST /threads/:id/messages")).toHaveLength(1),
    );
    expect(api.called("POST /threads/:id/messages")[0].body).toMatchObject({
      text: "ping",
    });
    expect((box() as HTMLTextAreaElement).value).toBe("");
    expect(screen.getByText("ping")).not.toBeNull();
    await waitFor(() =>
      expect(screen.getByText(t("chat.status.sent"))).not.toBeNull(),
    );
  });

  it("queued_messages_can_be_interjected_or_cancelled", async () => {
    const api = await ready(
      mkPage({
        running: true,
        queue: [
          {
            seq: 5,
            at_ms: 1,
            text: "wait for me",
            now: false,
            attachments: [],
          },
        ],
      }),
    );
    api.on("POST /threads/:id/queue/:seq/now", { ok: true });
    api.on("POST /threads/:id/queue/:seq/cancel", { ok: true });
    const line = document.querySelector(
      "[data-queued='5'].queued",
    ) as HTMLElement;
    expect(line.textContent).toContain("wait for me");
    const [inter, cancel] = Array.from(line.querySelectorAll("button"));
    fireEvent.click(inter);
    fireEvent.click(cancel);
    await waitFor(() => {
      expect(api.called("POST /threads/:id/queue/:seq/now")[0].path).toBe(
        "/threads/1/queue/5/now",
      );
      expect(api.called("POST /threads/:id/queue/:seq/cancel")).toHaveLength(1);
    });
  });

  it("stop_puts_the_unread_messages_back_in_the_box", async () => {
    const api = await ready(mkPage({ running: true }));
    api.on("POST /threads/:id/stop", {
      stopped: true,
      returned: ["one", "two"],
    });
    fireEvent.change(box(), { target: { value: "mine" } });
    fireEvent.click(screen.getByLabelText(t("chat.composer.stop")));
    await waitFor(() =>
      expect((box() as HTMLTextAreaElement).value).toBe("one\ntwo\nmine"),
    );
  });

  it("waiting_for_a_slot_shows_the_note_and_failures_show_an_error", async () => {
    const api = await ready(mkPage({ queued: true }));
    expect(screen.getByText(t("chat.status.waitTurn"))).not.toBeNull();
    api.on("POST /threads/:id/stop", () => new Response("{}", { status: 500 }));
    fireEvent.click(screen.getByLabelText(t("chat.composer.stop")));
    await waitFor(() =>
      expect(document.querySelector("p.error")).not.toBeNull(),
    );
  });

  it("live_events_add_the_answer_and_status_follows", async () => {
    await ready(mkPage({ items: [userItem(1, "q")], last_seq: 1 }));
    act(() => push("turn.started", {}, { turn_id: 9 }));
    act(() => push("text.delta", { text: "streamed words" }, { turn_id: 9 }));
    await waitFor(() =>
      expect(screen.queryByText(/streamed words/)).not.toBeNull(),
    );
    act(() => push("turn.ended", { reason: "done" }, { turn_id: 9 }));
    act(() => push("chat.notice", { text: "limit reached" }));
    // a notice after an answer waits in its 「看過程」
    fireEvent.click(await screen.findByText(t("chat.stepsLine.view")));
    await screen.findByText("limit reached");
  });

  it("forked_thread_shows_where_it_came_from_with_a_link", async () => {
    await ready(
      mkPage({
        items: [userItem(5, "new")],
        inherited: [userItem(1, "from before")],
        forked_from: { thread_id: 4, title: "Parent", seq: 3 },
      }),
    );
    expect(screen.getByText("from before")).not.toBeNull();
    const link = screen.getByText(
      t("chat.msg.forkedFrom", { title: "Parent" }),
    );
    expect(link.getAttribute("href")).toBe("#/chat/1/4/3");
  });

  it("group_chat_names_who_is_answering", async () => {
    const api = fakeApi({
      ...routes(
        mkPage({
          items: [userItem(1, "q"), botItem(2, "from b", { speaker: 2 })],
          last_seq: 2,
        }),
      ),
      "GET /bots": {
        bots: [mkBot({ id: 2, name: "Bea" }), mkBot({ id: 3, name: "Cy" })],
      },
    });
    render(
      <ChatView
        bot={mkBot({ id: 9, kind: "group", name: "Grp", members: [2, 3] })}
        threadId={1}
      />,
    );
    await waitFor(() => expect(api.called("GET /bots")).toHaveLength(1));
    await screen.findByText("from b");
    expect(document.body.textContent).toContain("Bea");
  });

  const answered = () =>
    mkPage({
      items: [
        userItem(1, "q"),
        botItem(2, "> quoted\n\nthe answer", { end_seq: 3 }),
      ],
      last_seq: 3,
    });
  const openMenu = () => {
    const more = screen.getAllByLabelText(t("chat.msg.moreOptions"));
    fireEvent.click(more[more.length - 1]);
  };

  it("menu_select_puts_the_text_in_the_select_panel_and_done_closes_it", async () => {
    await ready(answered());
    openMenu();
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("chat.menu.select") }),
    );
    const panel = screen.getByLabelText(t("chat.select.label"));
    expect(panel.textContent).toContain("the answer");
    fireEvent.click(screen.getByText(t("chat.select.done")));
    expect(screen.queryByLabelText(t("chat.select.label"))).toBeNull();
  });

  it("menu_quote_shows_a_reply_bar_and_the_next_send_carries_the_quote", async () => {
    const api = await ready(answered());
    api.on("POST /threads/:id/messages", {
      seq: 4,
      queued: false,
      duplicate: false,
    });
    openMenu();
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("chat.menu.quote") }),
    );
    fireEvent.change(box(), { target: { value: "answer to that" } });
    fireEvent.keyDown(box(), { key: "Enter" });
    await waitFor(() =>
      expect(api.called("POST /threads/:id/messages")).toHaveLength(1),
    );
    const body = api.called("POST /threads/:id/messages")[0].body as {
      text: string;
    };
    expect(body.text).toContain("the answer");
    expect(body.text.endsWith("answer to that")).toBe(true);
  });

  it("menu_regenerate_and_fork_call_the_server", async () => {
    const api = await ready(answered());
    api.on("POST /threads/:id/regenerate", { ok: true });
    api.on("POST /threads/:id/fork", { id: 77, bot_id: 1, title: "" });
    openMenu();
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("chat.msg.regenerate") }),
    );
    await waitFor(() =>
      expect(api.called("POST /threads/:id/regenerate")).toHaveLength(1),
    );
    openMenu();
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("chat.menu.fork") }),
    );
    await waitFor(() => expect(window.location.hash).toBe("#/chat/1/77"));
    expect(api.called("POST /threads/:id/fork")[0].body).toEqual({ seq: 3 });
  });

  it("failed_fork_leaves_the_address_alone", async () => {
    const api = await ready(answered());
    api.on("POST /threads/:id/fork", () => new Response("{}", { status: 500 }));
    openMenu();
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("chat.menu.fork") }),
    );
    await waitFor(() =>
      expect(api.called("POST /threads/:id/fork")).toHaveLength(1),
    );
    expect(window.location.hash).toBe("");
  });

  it("reacting_to_an_answer_posts_the_reaction", async () => {
    const api = await ready(answered());
    api.on("POST /threads/:id/reactions", { ok: true });
    const add = screen.getAllByLabelText(t("chat.react.add"));
    fireEvent.click(add[add.length - 1]);
    const pick = document.querySelector<HTMLElement>(
      ".react-pop button, [role=dialog] button, .react-grid button",
    );
    expect(pick).not.toBeNull();
    fireEvent.click(pick as HTMLElement);
    await waitFor(() =>
      expect(api.called("POST /threads/:id/reactions")).toHaveLength(1),
    );
    expect(api.called("POST /threads/:id/reactions")[0].body).toMatchObject({
      seq: 2,
      on: true,
    });
  });

  it("a conversation that cannot be read says so and is read again with 重試; an unsent message can be deleted", async () => {
    let broken = true;
    fakeApi({
      ...routes(),
      "GET /threads/:id/messages": () =>
        broken
          ? reply(500, {})
          : mkPage({ items: [userItem(1, "還在")], last_seq: 1 }),
      "POST /threads/:id/messages": () => reply(500, {}),
    });
    render(<ChatView bot={mkBot()} threadId={1} />);
    const note = await screen.findByRole("alert");
    expect(note.textContent).toContain("這段對話讀不到");
    broken = false;
    fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
    expect(await screen.findByText("還在")).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
    fireEvent.change(box(), { target: { value: "送不出去的" } });
    fireEvent.keyDown(box(), { key: "Enter" });
    fireEvent.click(
      await screen.findByRole("button", { name: t("chat.msg.discard") }),
    );
    expect(screen.queryByText("送不出去的")).toBeNull();
  });

  it("the plan waiting for an answer is still there after coming back to the conversation", async () => {
    const plan = [
      "- [ ] \u8a08\u756b\u76ee\u6a19\uff1aNew home page",
      "- [ ] read the page",
    ].join("\n");
    await ready(mkPage({ work_notes: plan }));
    screen.getByText("New home page");
    screen.getByRole("button", { name: t("chat.goalPlan.approve") });
    // a reply that comes in while it is open replaces it
    push("work.notes", { text: "- [ ] read the page" });
    await waitFor(() => expect(screen.queryByText("New home page")).toBeNull());
  });
});

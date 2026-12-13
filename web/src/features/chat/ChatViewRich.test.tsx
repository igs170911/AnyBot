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
import type { ChatItem } from "../../lib/api";
import {
  botItem,
  mkBot,
  mkPage,
  push,
  stubBrowser,
  userItem,
} from "../../lib/chatKit.testutil";
import type { StepLine } from "../../lib/chatTypes";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { ChatView } from "./ChatView";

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
  restore();
  vi.unstubAllGlobals();
});

const step = (over: Partial<StepLine> = {}): StepLine => ({
  id: "s1",
  name: "shell",
  args: { cmd: "ls" },
  state: "done",
  result: "file-a\nfile-b",
  duration_ms: 5,
  seq: 4,
  ...over,
});

const open = async (items: ChatItem[], extra: Record<string, unknown> = {}) => {
  const api = fakeApi({
    "GET /threads/:id/messages": mkPage({ items, last_seq: 50 }),
    "POST /threads/:id/viewed": { ok: true },
    "POST /threads/:id/read": { ok: true },
    "GET /threads/:id/draft": { text: "" },
    "GET /providers": { providers: [{ id: 5, name: "Svc" }] },
    "GET /bots/:id": {
      ...mkBot(),
      threads: 1,
      models: { main: null, fallbacks: [] },
    },
    "GET /threads/:id/context": {
      tokens: 1,
      window: 2,
      percent: 50,
      start_pct: 70,
      stop_pct: 90,
      summarized: false,
    },
    ...extra,
  });
  render(<ChatView bot={mkBot()} threadId={1} />);
  await waitFor(() =>
    expect(api.called("POST /threads/:id/viewed")).toHaveLength(1),
  );
  return api;
};

describe("ChatView rich answers", () => {
  it("steps_line_opens_the_steps_and_a_step_shows_result_and_prompt", async () => {
    const api = await open(
      [userItem(1, "q"), botItem(2, "done", { steps: [step()] })],
      {
        "GET /threads/:id/steps/:seq/prompt": {
          step: 4,
          messages: [
            {
              role: "user",
              parts: [{ type: "text", text: "the prompt body" }],
            },
          ],
        },
      },
    );
    fireEvent.click(document.querySelector(".steps-line") as HTMLElement);
    const list = screen.getByLabelText(t("chat.steps.label"));
    fireEvent.click(list.querySelector(".step-line") as HTMLElement);
    expect(screen.getByText(/file-a/)).not.toBeNull();
    await screen.findByText(/the prompt body/);
    expect(api.called("GET /threads/:id/steps/:seq/prompt")[0].path).toBe(
      "/threads/1/steps/4/prompt",
    );
    fireEvent.click(list.querySelector(".step-line") as HTMLElement);
    expect(screen.queryByText(/file-a/)).toBeNull();
  });

  it("an_edit_step_shows_its_diff_and_a_gone_prompt_says_so", async () => {
    await open([
      userItem(1, "q"),
      botItem(2, "edited", {
        steps: [
          step({
            name: "edit",
            result: null,
            detail: {
              kind: "diff",
              path: "a.txt",
              created: false,
              added: 1,
              removed: 1,
              cut: true,
              diff: "--- a\n+++ b\n@@ -1 +1 @@\n-old line\n+new line\n same\n",
            },
          }),
        ],
      }),
    ]);
    fireEvent.click(document.querySelector(".steps-line") as HTMLElement);
    fireEvent.click(document.querySelector(".step-line") as HTMLElement);
    expect(
      document.querySelector(".diff-line.diff-add")?.textContent,
    ).toContain("new line");
    expect(
      document.querySelector(".diff-line.diff-del")?.textContent,
    ).toContain("old line");
    expect(screen.getByText(t("stepResult.cut"))).not.toBeNull();
    await screen.findByText(t("stepResult.promptGone"));
  });

  it("a_running_step_shows_live_output", async () => {
    await open([
      userItem(1, "q"),
      botItem(2, "", {
        status: "running",
        steps: [step({ state: "running", result: null, live: "tick 1" })],
      }),
    ]);
    fireEvent.click(document.querySelector(".steps-line") as HTMLElement);
    fireEvent.click(document.querySelector(".step-line") as HTMLElement);
    expect(document.querySelector("[data-live]")?.textContent).toBe("tick 1");
  });

  it("a_step_waiting_in_line_for_the_screen_says_so_in_words", async () => {
    const live = '@i18n:{"code":"screen_queue","params":{"bot":"小幫手"}}';
    await open([
      userItem(1, "q"),
      botItem(2, "", {
        status: "running",
        steps: [step({ state: "running", result: null, live })],
      }),
    ]);
    fireEvent.click(document.querySelector(".steps-line") as HTMLElement);
    fireEvent.click(document.querySelector(".step-line") as HTMLElement);
    expect(document.querySelector("[data-live]")?.textContent).toBe(
      t("err.screen_queue", { bot: "小幫手" }),
    );
  });

  it("an_approval_card_sends_the_answer_for_its_turn", async () => {
    const api = await open(
      [
        userItem(1, "q"),
        botItem(2, "", {
          status: "running",
          turn_id: 9,
          card: {
            kind: "approve",
            id: "c1",
            thread_id: 1,
            tool: "shell",
            machine: "this",
            mode: "ask",
            why: "no_rule",
            unreadable: null,
            rule: null,
            shown: "rm x",
            actions: [],
            drafts: [],
            deadline_ms: Date.now() + 60000,
          },
        }),
      ],
      { "POST /gate/answer": { ok: true } },
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("gate.card.allowOnce") }),
    );
    await waitFor(() =>
      expect(api.called("POST /gate/answer")).toHaveLength(1),
    );
    expect(api.called("POST /gate/answer")[0].body).toMatchObject({
      thread_id: 1,
      turn_id: 9,
      call_id: "c1",
      choice: "allow_once",
    });
  });

  it("limit_and_stuck_cards_post_the_decision", async () => {
    const api = await open(
      [
        userItem(1, "q"),
        botItem(2, "", {
          status: "running",
          card: { kind: "limit", steps: 50, limit: 50 },
        }),
      ],
      { "POST /threads/:id/decide": { ok: true } },
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("chat.loop.resume") }),
    );
    await waitFor(() =>
      expect(api.called("POST /threads/:id/decide")).toHaveLength(1),
    );
    expect(api.called("POST /threads/:id/decide")[0].body).toEqual({
      decision: "continue",
    });
  });

  it("an_interrupted_last_answer_offers_continue", async () => {
    const api = await open(
      [
        userItem(1, "q"),
        botItem(2, "half", {
          status: "interrupted",
          resume: [{ name: "shell", state: "maybe" }],
        }),
      ],
      { "POST /threads/:id/resume": { ok: true } },
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("chat.loop.resume") }),
    );
    await waitFor(() =>
      expect(api.called("POST /threads/:id/resume")).toHaveLength(1),
    );
  });

  it("a_failed_answer_names_the_service_and_offers_retry", async () => {
    const api = await open(
      [
        userItem(1, "q"),
        botItem(2, "", {
          status: "failed",
          provider_id: 5,
          error: { kind: "interrupted", message: "x" },
        }),
      ],
      { "POST /threads/:id/regenerate": { ok: true } },
    );
    fireEvent.click(
      await screen.findByRole("button", { name: t("chat.err.retry") }),
    );
    await waitFor(() =>
      expect(api.called("POST /threads/:id/regenerate")).toHaveLength(1),
    );
  });

  it("a_regenerated_answer_has_a_version_switch", async () => {
    await open([
      userItem(1, "q"),
      botItem(3, "second try", { versions: [botItem(2, "first try")] }),
    ]);
    expect(screen.getByText("second try")).not.toBeNull();
    fireEvent.click(screen.getByLabelText(t("chat.reply.prev")));
    expect(screen.getByText("first try")).not.toBeNull();
    fireEvent.click(screen.getByLabelText(t("chat.reply.next")));
    expect(screen.getByText("second try")).not.toBeNull();
  });

  it("a_summary_line_opens_and_a_stopped_answer_says_so", async () => {
    await open([
      { kind: "summary", seq: 1, at_ms: 1, text: "earlier we spoke" },
      userItem(2, "q"),
      botItem(3, "cut short", { status: "stopped" }),
    ]);
    expect(screen.queryByText("earlier we spoke")).toBeNull();
    fireEvent.click(screen.getByText(t("chat.msg.summary")));
    expect(screen.getByText("earlier we spoke")).not.toBeNull();
    expect(document.body.textContent).toContain(t("chat.msg.stopped"));
  });

  // FR-chat-32
  it("an_answer_that_arrived_while_away_is_marked_unread", async () => {
    const api = fakeApi({
      "GET /threads/:id/messages": mkPage({
        items: [userItem(1, "q"), botItem(2, "new answer")],
        read_seq: 1,
        last_seq: 2,
      }),
      "POST /threads/:id/viewed": { ok: true },
      "POST /threads/:id/read": { ok: true },
      "GET /threads/:id/draft": { text: "" },
      "GET /providers": { providers: [] },
      "GET /threads/:id/context": {
        tokens: 1,
        window: 2,
        percent: 5,
        start_pct: 70,
        stop_pct: 90,
        summarized: false,
      },
    });
    render(<ChatView bot={mkBot()} threadId={1} />);
    await screen.findByText(t("chat.msg.unread"));
    await waitFor(() =>
      expect(api.called("POST /threads/:id/read")).toHaveLength(1),
    );
  });

  // FR-act-13
  it("a_search_jump_scrolls_to_and_marks_the_message", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const scroll = vi.fn();
    Element.prototype.scrollIntoView = scroll;
    fakeApi({
      "GET /threads/:id/messages": mkPage({
        items: [userItem(1, "a"), userItem(2, "b")],
        last_seq: 2,
      }),
      "POST /threads/:id/viewed": { ok: true },
      "POST /threads/:id/read": { ok: true },
      "GET /threads/:id/draft": { text: "" },
      "GET /providers": { providers: [] },
      "GET /threads/:id/context": {
        tokens: 1,
        window: 2,
        percent: 5,
        start_pct: 70,
        stop_pct: 90,
        summarized: false,
      },
    });
    render(<ChatView bot={mkBot()} threadId={1} seq={2} />);
    await waitFor(() =>
      expect(
        document.querySelector("[data-seq='2']")?.classList.contains("marked"),
      ).toBe(true),
    );
    expect(scroll).toHaveBeenCalledWith({ block: "center" });
    await act(() => vi.advanceTimersByTimeAsync(2600));
    expect(
      document.querySelector("[data-seq='2']")?.classList.contains("marked"),
    ).toBe(false);
    vi.useRealTimers();
  });

  it("reaction_pills_show_and_clicking_one_removes_it", async () => {
    const api = await open(
      [userItem(1, "q"), botItem(2, "ok", { reactions: ["👍"] })],
      {
        "POST /threads/:id/reactions": { ok: true },
      },
    );
    fireEvent.click(screen.getByLabelText(t("chat.react.remove", { e: "👍" })));
    await waitFor(() =>
      expect(api.called("POST /threads/:id/reactions")).toHaveLength(1),
    );
    expect(api.called("POST /threads/:id/reactions")[0].body).toEqual({
      seq: 2,
      emoji: "👍",
      on: false,
    });
    act(() => push("chat.reaction", {}));
  });
});

it("does not reset an interactive answer on an unrelated chat event", async () => {
  await open([userItem(1, "q"), botItem(2, "done")], {
    "GET /threads/:id/surfaces": {
      surfaces: [
        {
          surface: {
            schema_version: 1,
            surface_id: "work",
            revision: 1,
            title: "Work",
            fallback_text: "Review",
            root: "r",
            nodes: [
              { id: "r", type: "checklist", props: { items: ["Review"] } },
            ],
          },
          state: {},
        },
      ],
    },
  });
  const item = await screen.findByRole("checkbox", { name: "Review" });
  fireEvent.click(item);
  await act(async () => push("chat.reaction", {}));
  expect(await screen.findByRole("checkbox", { name: "Review" })).toBe(item);
});

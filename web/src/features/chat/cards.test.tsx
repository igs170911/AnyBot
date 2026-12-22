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
import { push, stubBrowser } from "../../lib/chatKit.testutil";
import type { StepLine } from "../../lib/chatTypes";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { ChatTitle } from "./ChatTitle";
import { FileCards, sentFiles } from "./FileCards";
import { StuckCard } from "./LoopCards";

vi.mock("../../lib/eventStream", async (orig) =>
  (await import("../../lib/chatKit.testutil")).streamMock(await orig()),
);

let restore = () => {};
beforeEach(() => {
  restore = stubBrowser();
});
afterEach(() => {
  cleanup();
  restore();
  vi.unstubAllGlobals();
});

describe("StuckCard", () => {
  const card = {
    kind: "stuck" as const,
    reason: "loop",
    summary: "went round",
    tried: "ls twice",
    why: "no idea",
    methods: ["try A", "try B"],
    need: "a hint",
  };

  it("method_buttons_answer_with_their_index", () => {
    const onDecide = vi.fn();
    render(<StuckCard card={card} onDecide={onDecide} />);
    expect(screen.getByText("ls twice")).not.toBeNull();
    fireEvent.click(screen.getAllByRole("button", { name: /B/ })[0]);
    expect(onDecide).toHaveBeenCalledWith({ decision: "method", index: 1 });
  });

  it("teaching_needs_text_and_sends_it", () => {
    const onDecide = vi.fn();
    render(<StuckCard card={{ ...card, methods: [] }} onDecide={onDecide} />);
    fireEvent.click(screen.getByRole("button", { name: t("chat.loop.teach") }));
    const send = screen.getByRole("button", {
      name: t("chat.loop.send"),
    }) as HTMLButtonElement;
    expect(send.disabled).toBe(true);
    fireEvent.change(screen.getByLabelText(t("chat.loop.teachLabel")), {
      target: { value: "do X" },
    });
    fireEvent.click(send);
    expect(onDecide).toHaveBeenCalledWith({ decision: "teach", text: "do X" });
  });

  it("stop_answers_stop", () => {
    const onDecide = vi.fn();
    render(<StuckCard card={card} onDecide={onDecide} />);
    fireEvent.click(screen.getByRole("button", { name: t("chat.loop.stop") }));
    expect(onDecide).toHaveBeenCalledWith({ decision: "stop" });
  });
});

describe("ChatTitle", () => {
  it("shows_the_title_and_follows_renames", async () => {
    const api = fakeApi({ "GET /threads/:id": { id: 3, title: "First" } });
    render(<ChatTitle threadId={3} menu={<i data-testid="menu" />} />);
    await screen.findByText("First");
    expect(screen.getByTestId("menu")).not.toBeNull();
    api.on("GET /threads/:id", { id: 3, title: "Second" });
    act(() => push("thread.renamed", {}, { thread_id: 4 }));
    act(() => push("thread.titled", {}, { thread_id: 3 }));
    await screen.findByText("Second");
    expect(api.called("GET /threads/:id")).toHaveLength(2);
  });

  it("a slow answer for the conversation before never becomes this one's title", async () => {
    let slow = (_: unknown) => {};
    fakeApi({
      "GET /threads/:id": (_b: unknown, p: Record<string, string>) =>
        p.id === "3"
          ? new Promise((done) => {
              slow = done;
            })
          : { id: 4, title: "Fourth" },
    });
    const { rerender } = render(<ChatTitle threadId={3} />);
    rerender(<ChatTitle threadId={4} />);
    await screen.findByText("Fourth");
    await act(async () => slow({ id: 3, title: "Third" }));
    expect(screen.queryByText("Third")).toBeNull();
  });

  it("falls_back_to_new_chat_and_lets_a_switcher_draw_it", () => {
    fakeApi({});
    render(
      <ChatTitle
        switcher={(title) => <button type="button">{title}</button>}
      />,
    );
    expect(
      screen.getByRole("button", { name: t("chat.msg.newChat") }),
    ).not.toBeNull();
  });
});

describe("FileCards", () => {
  const file = (over = {}) => ({
    id: "f1",
    name: "report.pdf",
    bytes: 2048,
    mime: "application/pdf",
    kind: "doc",
    sha256: "abcdef0123456789",
    ...over,
  });
  const sent = (f = file()): StepLine => ({
    id: "s",
    name: "send_file",
    args: {},
    state: "done",
    result: null,
    duration_ms: 1,
    seq: 1,
    detail: { kind: "file", file: f },
  });

  it("only_finished_send_file_steps_count", () => {
    const running = { ...sent(), state: "running" as const };
    expect(sentFiles([running, { ...sent(), name: "shell" }])).toEqual([]);
    expect(sentFiles(undefined)).toEqual([]);
    expect(sentFiles([sent()])).toHaveLength(1);
  });

  it("a_screenshot_put_in_the_chat_counts_but_a_plain_one_does_not", () => {
    const shot = (shown: boolean): StepLine => ({
      ...sent(),
      name: "computer",
      detail: { kind: "file", file: file(), ...(shown ? { shown: true } : {}) },
    });
    expect(sentFiles([shot(true)])).toHaveLength(1);
    expect(sentFiles([shot(false)])).toEqual([]);
  });

  it("a_card_shows_name_size_and_a_download_link_and_follows_viewed_events", async () => {
    const api = fakeApi({
      "GET /files/:id": { file: { viewed: false }, views: [] },
      "POST /files/:id/view": { ok: true },
    });
    const { container } = render(<FileCards steps={[sent()]} />);
    expect(screen.getByText("report.pdf")).not.toBeNull();
    const dl = container.querySelector("a.fc-dl") as HTMLAnchorElement;
    expect(dl.getAttribute("href")).toContain("/files/f1");
    await waitFor(() => expect(api.called("GET /files/:id")).toHaveLength(1));
    api.on("GET /files/:id", { file: { viewed: true }, views: [] });
    act(() => push("file.viewed", { file_id: "other" }));
    act(() => push("file.viewed", { file_id: "f1" }));
    await waitFor(() => expect(api.called("GET /files/:id")).toHaveLength(2));
  });

  it("an_image_shows_a_thumbnail_and_the_card_opens_a_preview", async () => {
    fakeApi({ "GET /files/:id": { file: { viewed: true }, views: [] } });
    const { container } = render(
      <FileCards
        steps={[
          sent(file({ kind: "image", mime: "image/png", name: "p.png" })),
        ]}
      />,
    );
    expect(container.querySelector("img.fc-thumb")).not.toBeNull();
    fireEvent.click(screen.getByLabelText("p.png"));
    // the preview is loaded when first opened (its own chunk): give it longer than the default 1 s
    await waitFor(
      () =>
        expect(
          document.querySelector(".overlay, [role=dialog]"),
        ).not.toBeNull(),
      { timeout: 5000 },
    );
  });
});

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { closeLive, useLive } from "../../lib/liveStore";
import { TurnCard } from "./LoopCards";

const status = vi.fn();
vi.mock("../../lib/browserLive", () => ({
  browserLiveApi: { status: (...a: unknown[]) => status(...(a as [])) },
}));

afterEach(cleanup);

const ask = (choices: string[]) =>
  ({
    kind: "ask",
    id: "q1",
    question: "部署到哪裡？",
    choices,
    deadline_ms: Date.now() + 60_000,
  }) as const;

const Probe = () => <i data-testid="live">{JSON.stringify(useLive())}</i>;

describe("the question card", () => {
  it("says who asks and answers with the choice clicked", () => {
    const onDecide = vi.fn();
    render(
      <TurnCard
        card={ask(["正式機", "測試機"])}
        turnId={1}
        botName="小幫手"
        onDecide={onDecide}
      />,
    );
    expect(screen.getByRole("region", { name: "小幫手 問你" })).toBeTruthy();
    expect(screen.getByText("部署到哪裡？")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "測試機" }));
    expect(onDecide).toHaveBeenCalledWith({
      decision: "answer",
      text: "測試機",
    });
  });

  // FR-br-19
  it("shows a question and choices the server wrote as codes, and answers with the code", () => {
    const onDecide = vi.fn();
    const send = '@i18n:{"code":"post_check_send"}';
    render(
      <TurnCard
        card={{
          ...ask([send, '@i18n:{"code":"post_check_stop"}']),
          question:
            '@i18n:{"code":"post_check_failed","params":{"why":"no model"}}',
        }}
        turnId={1}
        botName="小幫手"
        onDecide={onDecide}
      />,
    );
    expect(screen.getByText(/no model/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "直接送出" }));
    expect(onDecide).toHaveBeenCalledWith({ decision: "answer", text: send });
  });

  // FR-br-15
  it("offers_the_live_view_only_while_the_bot_has_a_page_open", async () => {
    status.mockResolvedValueOnce({ live: true, taken: false });
    const { unmount } = render(
      <TurnCard
        card={ask([])}
        turnId={1}
        threadId={5}
        botName="小幫手"
        onDecide={vi.fn()}
      />,
    );
    expect(
      await screen.findByRole("button", { name: t("threads.live.open") }),
    ).toBeTruthy();
    unmount();
    status.mockResolvedValueOnce({ live: false, taken: false });
    render(
      <TurnCard
        card={ask([])}
        turnId={1}
        threadId={5}
        botName="小幫手"
        onDecide={vi.fn()}
      />,
    );
    await Promise.resolve();
    expect(
      screen.queryByRole("button", { name: t("threads.live.open") }),
    ).toBeNull();
  });

  it("takes an answer in the user's own words, not an empty one", () => {
    const onDecide = vi.fn();
    render(
      <TurnCard
        card={ask([])}
        turnId={1}
        botName="小幫手"
        onDecide={onDecide}
      />,
    );
    const send = screen.getByRole("button", { name: t("chat.loop.send") });
    expect((send as HTMLButtonElement).disabled).toBe(true);
    const box = screen.getByRole("textbox", { name: t("chat.loop.askOwn") });
    fireEvent.change(box, { target: { value: "先備份再說" } });
    fireEvent.click(send);
    expect(onDecide).toHaveBeenCalledWith({
      decision: "answer",
      text: "先備份再說",
    });
  });

  it("Enter sends the own answer, Shift+Enter only breaks the line", () => {
    const onDecide = vi.fn();
    render(
      <TurnCard
        card={ask([])}
        turnId={1}
        botName="小幫手"
        onDecide={onDecide}
      />,
    );
    const box = screen.getByRole("textbox", { name: t("chat.loop.askOwn") });
    fireEvent.keyDown(box, { key: "Enter" });
    expect(onDecide).not.toHaveBeenCalled();
    fireEvent.change(box, { target: { value: "好" } });
    fireEvent.keyDown(box, { key: "Enter", shiftKey: true });
    expect(onDecide).not.toHaveBeenCalled();
    fireEvent.keyDown(box, { key: "Enter" });
    expect(onDecide).toHaveBeenCalledWith({ decision: "answer", text: "好" });
  });
});

describe("the question card and a screen", () => {
  // FR-scr-16
  it("offers_the_live_view_of_the_screen_the_conversation_holds", async () => {
    status.mockResolvedValue({ live: false, taken: false });
    const api = fakeApi({
      "GET /threads/:id/screen": {
        machine: { id: 2, name: "nas", is_host: false },
        taken: false,
      },
    });
    render(
      <>
        <TurnCard
          card={ask([])}
          turnId={1}
          threadId={5}
          botName="小幫手"
          onDecide={vi.fn()}
        />
        <Probe />
      </>,
    );
    fireEvent.click(
      await screen.findByRole("button", { name: t("threads.live.open") }),
    );
    expect(api.called("GET /threads/:id/screen")).toHaveLength(1);
    expect(screen.getByTestId("live").textContent).toContain('"machine":2');
    closeLive();
  });
});

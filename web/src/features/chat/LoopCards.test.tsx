import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { closeLive, useLive } from "../../lib/liveStore";
import { TurnCard } from "./LoopCards";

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

  it("in the chat there is no second box: the card points at the one below", () => {
    const draw = (choices: string[]) => (
      <TurnCard
        card={ask(choices)}
        turnId={1}
        botName="小幫手"
        boxBelow
        onDecide={() => {}}
      />
    );
    const { rerender } = render(draw([]));
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.getByText(t("chat.loop.askBelowOnly"))).not.toBeNull();
    rerender(draw(["好", "不要"]));
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.getByText(t("chat.loop.askBelow"))).not.toBeNull();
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

describe("the question card and the Bot's picture", () => {
  const card = (thread: number) => (
    <>
      <TurnCard
        card={ask([])}
        turnId={1}
        threadId={thread}
        botName="小幫手"
        onDecide={vi.fn()}
      />
      <Probe />
    </>
  );

  // FR-br-15, FR-scr-16
  it("opens_the_drawer_once_when_the_bot_has_a_picture_and_the_button_opens_it_again", async () => {
    const api = fakeApi({
      "GET /threads/:id/live": {
        current: "browser",
        browser: {
          machine: { id: 1, name: "studio", is_host: true },
          taken: false,
        },
        screen: null,
      },
    });
    const { rerender } = render(card(5));
    const open = await screen.findByRole("button", {
      name: t("threads.live.open"),
    });
    await waitFor(() =>
      expect(screen.getByTestId("live").textContent).toContain('"open":true'),
    );
    // the person closes it: it does not come back by itself
    act(() => closeLive());
    rerender(card(5));
    expect(api.called("GET /threads/:id/live")).toHaveLength(1);
    expect(screen.getByTestId("live").textContent).toContain('"open":false');
    fireEvent.click(open);
    expect(screen.getByTestId("live").textContent).toContain('"open":true');
    closeLive();
  });

  it("neither_opens_nor_offers_anything_when_the_bot_has_no_picture", async () => {
    const api = fakeApi({
      "GET /threads/:id/live": { current: "none", browser: null, screen: null },
    });
    render(card(5));
    await waitFor(() =>
      expect(api.called("GET /threads/:id/live")).toHaveLength(1),
    );
    expect(
      screen.queryByRole("button", { name: t("threads.live.open") }),
    ).toBeNull();
    expect(screen.getByTestId("live").textContent).toContain('"open":false');
  });

  // #670: a captcha in the Bot's own tab opens that tab, even when the Bot last looked at the screen
  it("opens_the_picture_a_handed_over_step_names", async () => {
    const api = fakeApi({
      "GET /threads/:id/live": {
        current: "screen",
        browser: null,
        screen: null,
      },
    });
    render(
      <>
        <TurnCard
          card={{ ...ask(["我完成了", "跳過"]), show: "browser" }}
          turnId={1}
          threadId={5}
          botName="小幫手"
          onDecide={vi.fn()}
        />
        <Probe />
      </>,
    );
    await waitFor(() =>
      expect(screen.getByTestId("live").textContent).toContain(
        '"open":true,"pick":"browser"',
      ),
    );
    expect(api.called("GET /threads/:id/live")).toHaveLength(0);
    act(() => closeLive());
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.open") }),
    );
    expect(screen.getByTestId("live").textContent).toContain(
      '"pick":"browser"',
    );
    closeLive();
  });
});

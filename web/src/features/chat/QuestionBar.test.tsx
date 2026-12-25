import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { useRef } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { ChatItem } from "../../lib/api";
import { stubBrowser } from "../../ui/browser.testutil";
import { QuestionBar } from "./QuestionBar";

const items = [1, 3].map(
  (seq) => ({ kind: "user", seq, text: `問題${seq}`, at_ms: 0 }) as ChatItem,
);

/** Where each message is drawn; the window's top edge is at 0. */
let tops: Record<string, number> = {};
let height = 40;
const into = vi.fn();
beforeEach(() => {
  height = 40;
  stubBrowser();
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
    function (this: Element) {
      const top = tops[(this as HTMLElement).dataset.seq ?? ""] ?? 0;
      return { top, bottom: top + height } as DOMRect;
    },
  );
  Element.prototype.scrollIntoView = function (this: Element) {
    into((this as HTMLElement).dataset.seq);
  };
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  into.mockClear();
});

function Chat({ leave = () => {} }: { leave?: () => void }) {
  const box = useRef<HTMLDivElement>(null);
  return (
    <div ref={box} data-testid="box">
      <QuestionBar scroller={box} items={items} leave={leave} />
      {items.map((i) => (
        <div key={i.seq} className="msg-row user" data-seq={i.seq} />
      ))}
    </div>
  );
}

describe("the question over a long answer", () => {
  it("shows_once_the_question_is_out_of_view_and_goes_back_to_it", async () => {
    tops = { 1: 10, 3: 900 };
    const leave = vi.fn();
    render(<Chat leave={leave} />);
    expect(screen.queryByText("問題1")).toBeNull();
    tops = { 1: -500, 3: 400 };
    fireEvent.scroll(screen.getByTestId("box"));
    fireEvent.click(await screen.findByText("問題1"));
    expect(into).toHaveBeenCalledWith("1");
    expect(leave).toHaveBeenCalled();
    tops = { 1: 0, 3: 900 };
    fireEvent.scroll(screen.getByTestId("box"));
    await waitFor(() => expect(screen.queryByText("問題1")).toBeNull());
  });

  it("lists_every_question_and_goes_to_the_one_picked", async () => {
    tops = { 1: -500, 3: 400 };
    render(<Chat />);
    fireEvent.click(await screen.findByLabelText(t("chat.msg.questions")));
    const lines = screen.getAllByRole("menuitem");
    expect(lines.map((l) => l.textContent)).toEqual(["問題1", "問題3"]);
    fireEvent.click(lines[1] as HTMLElement);
    expect(into).toHaveBeenCalledWith("3");
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("stays_away_while_nothing_is_laid_out", async () => {
    height = 0;
    tops = { 1: 0, 3: 0 };
    render(<Chat />);
    await new Promise((done) => requestAnimationFrame(() => done(null)));
    await new Promise((done) => setTimeout(done, 50));
    expect(screen.queryByRole("button")).toBeNull();
  });
});

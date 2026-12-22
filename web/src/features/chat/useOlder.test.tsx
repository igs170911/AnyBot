import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import {
  botItem,
  mkBot,
  mkPage,
  stubBrowser,
  userItem,
} from "../../lib/chatKit.testutil";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { ChatView } from "./ChatView";
import { resetOutbox } from "./outbox";

vi.mock("../../lib/eventStream", async (orig) =>
  (await import("../../lib/chatKit.testutil")).streamMock(await orig()),
);

/** The top of the list is always in view: observing it reports at once, as a browser does. */
class InView {
  private live = true;
  constructor(private readonly tell: IntersectionObserverCallback) {}
  observe(target: Element) {
    queueMicrotask(() => {
      if (this.live)
        this.tell(
          [{ isIntersecting: true, target } as IntersectionObserverEntry],
          this as unknown as IntersectionObserver,
        );
    });
  }
  disconnect() {
    this.live = false;
  }
}

// React in a browser redraws on its own; inside act() a loop of requests stays hidden
const live = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
const LAST = mkPage({
  items: [userItem(11, "newest question"), botItem(12, "newest answer")],
  last_seq: 12,
  has_more: true,
  next_before: 11,
});
const page = (from: number, next: number | null) =>
  mkPage({
    items: [userItem(from, `question ${from}`)],
    last_seq: 12,
    has_more: next !== null,
    next_before: next,
  });

let restore = () => {};
beforeEach(() => {
  restore = stubBrowser();
  vi.stubGlobal("IntersectionObserver", InView);
  live.IS_REACT_ACT_ENVIRONMENT = false;
});
afterEach(() => {
  live.IS_REACT_ACT_ENVIRONMENT = true;
  cleanup();
  resetOutbox();
  restore();
  vi.unstubAllGlobals();
});

const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));

/** The chat with a server that answers each older page with `older(before)`. */
function open(older: (before: number) => unknown, seq?: number) {
  const asked: number[] = [];
  fakeApi({
    "GET /threads/:id/messages": async (
      _body: unknown,
      _params: unknown,
      url: URL,
    ) => {
      const before = url.searchParams.get("before");
      if (before === null) return LAST;
      asked.push(Number(before));
      await wait(5);
      return older(Number(before));
    },
    "POST /threads/:id/viewed": { ok: true },
    "POST /threads/:id/read": { ok: true },
    "GET /threads/:id/draft": { text: "" },
    "GET /providers": { providers: [] },
  });
  render(<ChatView bot={mkBot()} threadId={1} seq={seq} />);
  return asked;
}

describe("older messages", () => {
  for (const seq of [undefined, 3])
    it(`a page that fails is asked once and offers retry (${seq ? "from a search result" : "scrolled to the top"})`, async () => {
      let broken = true;
      const asked = open(
        (before) =>
          broken
            ? reply(500, { error: "disk is busy" })
            : page(before - 8, null),
        seq,
      );
      await screen.findByText("newest answer");
      await wait(300);
      expect(asked).toEqual([11]);
      screen.getByText(t("chat.err.older", { why: "disk is busy" }));
      broken = false;
      fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
      await screen.findByText("question 3");
      await wait(50);
      expect(asked).toEqual([11, 11]);
      expect(screen.queryByRole("alert")).toBeNull();
    });

  it("short pages keep loading until the conversation starts, each asked once", async () => {
    const asked = open((before) =>
      page(before - 2, before - 2 > 1 ? before - 2 : null),
    );
    await screen.findByText("question 1");
    await wait(50);
    expect(asked).toEqual([11, 9, 7, 5, 3]);
  });
});

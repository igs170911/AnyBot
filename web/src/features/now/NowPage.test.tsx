import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { Schedule } from "../../lib/api/schedule";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { fillIn } from "../../lib/fillIn";
import { bot, thread } from "../../lib/fixtures.testutil";
import { nowFlow, nowOf, nowThread, nowWaiting } from "../../lib/now.testutil";
import { currentToasts, resetToasts } from "../../ui/toastStore";
import { NowPage } from "./NowPage";
import { comingUp } from "./Upcoming";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

beforeEach(() => {
  window.location.hash = "#/now";
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

const BOTS = [bot(1, { name: "Ann" }), bot(2, { name: "Ben" })];
const ASK = {
  kind: "ask" as const,
  id: "q",
  question: "Who gets it?",
  choices: ["Wang", "Li"],
  deadline_ms: 0,
};

function page(now = nowOf(), extra: Record<string, unknown> = {}) {
  const api = fakeApi({
    "GET /now": now,
    "GET /providers": { providers: [] },
    "GET /schedule": { now_ms: 0, schedules: [], runs: [] },
    "GET /settings/:key": { value: 2, source: "device" },
    ...extra,
  });
  render(
    <NowPage
      bots={BOTS}
      draw={(ask, about, decide) => (
        <button
          type="button"
          onClick={() => decide({ decision: "answer", text: "Wang" })}
        >
          {`${ask.card.kind} ${about.botName} ${about.topic} ${about.href}`}
        </button>
      )}
    />,
  );
  return api;
}

describe("NowPage", () => {
  it("with nothing going on it offers ideas: one goes in the box, its subject ready to type over", async () => {
    page();
    fireEvent.click(
      await screen.findByRole("button", {
        name: new RegExp(t("now.idea.compareTitle")),
      }),
    );
    const box = screen.getByRole("textbox", {
      name: t("now.ask"),
    }) as HTMLTextAreaElement;
    const { text } = fillIn(t("now.idea.compare"));
    expect(box.value).toBe(text);
    expect(document.activeElement).toBe(box);
    const example = box.value.slice(box.selectionStart, box.selectionEnd);
    expect(t("now.idea.compare")).toContain(`\u3010${example}\u3011`);
  });

  it("the ideas make room as soon as something is going on", async () => {
    page(nowOf({ recent: [nowThread(8, { line: "Buy A" })] }));
    await screen.findByText(/Buy A/);
    expect(screen.queryByText(t("now.ideas"))).toBeNull();
  });

  it("keeps a line about a recovery key that was put off, until it is saved", async () => {
    const secrets = { secrets: [], locked: null, recovery_acknowledged: false };
    page(nowOf(), { "GET /secrets": secrets });
    const line = await screen.findByRole("link", {
      name: new RegExp(t("now.recovery")),
    });
    expect(line.getAttribute("href")).toBe("#/manage/security");
    cleanup();
    page(nowOf(), {
      "GET /secrets": { ...secrets, recovery_acknowledged: true },
    });
    await screen.findByText(t("now.nothing"));
    expect(screen.queryByText(t("now.recovery"))).toBeNull();
  });

  it("answers what waits on the spot, and what is answered goes away", async () => {
    const item = nowWaiting(7, {
      title: "Quote",
      ask: { turn_id: 1, speaker: 2, card: ASK },
    });
    const api = page(nowOf({ waiting: [item] }), {
      "POST /threads/:id/decide": { ok: true },
    });
    const card = await screen.findByText("ask Ben Quote #/chat/1/7");
    api.on("GET /now", nowOf());
    fireEvent.click(card);
    expect(await screen.findByText(t("now.nothing"))).toBeTruthy();
    const sent = api.called("POST /threads/:id/decide")[0];
    expect(sent.path).toBe("/threads/7/decide");
    expect(sent.body).toEqual({ decision: "answer", text: "Wang" });
  });

  it("a workflow that waits goes on, a cut one is picked up", async () => {
    const api = page(
      nowOf({ flows: [nowFlow(3), nowFlow(4, { state: "interrupted" })] }),
      {
        "POST /flow-runs/:id/continue": { ok: true },
        "POST /flow-runs/:id/resume": { ok: true },
      },
    );
    await screen.findByText("Send it?");
    for (const b of screen.getAllByRole("button", { name: t("now.goOn") }))
      fireEvent.click(b);
    await waitFor(() =>
      expect(api.called("POST /flow-runs/:id/resume")).toHaveLength(1),
    );
    expect(api.called("POST /flow-runs/:id/continue")[0].path).toBe(
      "/flow-runs/3/continue",
    );
  });

  it("says why something did not get done and tries it again", async () => {
    const lost = nowThread(9, {
      title: "Post",
      status: "failed",
      error: { kind: "unreachable", message: "", provider_id: null },
    });
    const api = page(
      nowOf({ recent: [lost, nowThread(8, { line: "Buy **A**" })] }),
      { "POST /threads/:id/regenerate": () => reply(409, { error: "busy" }) },
    );
    await screen.findByText("Post");
    // the reason itself, not only that it went wrong
    const why = t("now.undone", { why: "" }).trim();
    const said = screen.getByText(new RegExp(`^${why}.+`));
    expect(said.className).toBe("ui-list-problem");
    expect(screen.getByText(/Buy A/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("now.retry") }));
    await waitFor(() => expect(currentToasts()).toHaveLength(1));
    expect(api.called("POST /threads/:id/regenerate")[0].path).toBe(
      "/threads/9/regenerate",
    );
  });

  it("what is being worked on shows its last words, and a bar that claims no share of the work", async () => {
    page(
      nowOf({
        running: [
          nowThread(5, { title: "List", status: "running", line: "Part 4" }),
          nowThread(6, { title: "Old", status: "running", stuck: true }),
        ],
      }),
    );
    expect(await screen.findByText(/^Part 4 · /)).toBeTruthy();
    // it has said nothing yet: whose it is
    expect(screen.getByText(/^Ann · /)).toBeTruthy();
    const bars = screen.getAllByRole("progressbar");
    expect(bars).toHaveLength(1);
    expect(bars[0].hasAttribute("aria-valuenow")).toBe(false);
    expect(screen.getByText(t("now.stuck"))).toBeTruthy();
  });

  it("starts something new with the Bot used last, and a retry makes no second conversation", async () => {
    let up = false;
    const api = page(nowOf(), {
      "POST /bots/:id/threads": thread(30, 2),
      "POST /threads/:id/messages": () =>
        up ? { seq: 1, queued: false, duplicate: false } : reply(500),
    });
    const form = await screen.findByRole("form", { name: t("now.ask") });
    await within(form).findByText("Ben");
    const send = screen.getByRole("button", { name: t("now.send") });
    expect(send.hasAttribute("disabled")).toBe(true);
    const box = within(form).getByRole("textbox");
    fireEvent.change(box, { target: { value: "plan a trip" } });
    fireEvent.click(send);
    await waitFor(() => expect(currentToasts()).toHaveLength(1));
    up = true;
    fireEvent.keyDown(box, { key: "Enter" });
    await waitFor(() => expect(window.location.hash).toBe("#/chat/2/30"));
    expect(api.called("POST /bots/:id/threads")).toHaveLength(1);
  });

  it("says so when it cannot be read", async () => {
    page(nowOf(), { "GET /now": () => reply(500) });
    expect(await screen.findByText(t("now.failed"))).toBeTruthy();
  });
});

it("what comes next: the ones that paused themselves, then the nearest; not the ones the person paused", () => {
  const s = (id: number, over: Partial<Schedule>) =>
    ({ id, paused: false, paused_why: "", next_ms: null, ...over }) as Schedule;
  const all = [
    s(1, { next_ms: 30 }),
    s(2, { next_ms: 10 }),
    s(3, { paused: true, next_ms: 5 }),
    s(4, { paused: true, paused_why: "failed" }),
    s(5, {}),
  ];
  expect(comingUp(all).map((x) => x.id)).toEqual([4, 2, 1]);
});

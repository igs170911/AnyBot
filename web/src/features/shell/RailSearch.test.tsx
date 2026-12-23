import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

import { Rail } from "./Rail";

const BOTS = [
  bot(1, { name: "Alpha", description: "writes **reports**" }),
  bot(2, { name: "Beta" }),
];
const HITS = {
  results: [
    {
      kind: "message",
      bot_id: 2,
      thread_id: 7,
      thread_title: "Trip",
      seq: 4,
      snippet: "go to Rome",
    },
    {
      kind: "title",
      bot_id: 1,
      thread_id: 8,
      thread_title: "Rome again",
      seq: null,
      snippet: "",
    },
  ],
};

beforeEach(() => {
  window.location.hash = "#/";
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  }));
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function setup(
  routes: Record<string, unknown>,
  at: { current?: number; thread?: number } = {},
) {
  const api = fakeApi(routes);
  const close = vi.fn();
  const rail = (p: typeof at) => (
    <Rail
      view=""
      bots={BOTS}
      answering={{}}
      groups={[]}
      changed={() => {}}
      open={false}
      close={close}
      onLoggedOut={() => {}}
      {...p}
    />
  );
  const view = render(rail(at));
  return { api, close, move: (p: typeof at) => view.rerender(rail(p)) };
}

const box = () =>
  screen.getByLabelText(t("shell.find.label")) as HTMLInputElement;
const type = (v: string) => fireEvent.change(box(), { target: { value: v } });

describe("the search at the top of the rail", () => {
  // FR-bot-2
  it("finds Bots by name or description and conversations by what was said", async () => {
    const { api } = setup({ "GET /search": HITS });
    type("report");
    expect(screen.getByText("Alpha")).toBeTruthy();
    expect(screen.queryByText("Beta")).toBeNull();
    const hit = (await screen.findByText("go to Rome")).closest("a");
    expect(hit?.getAttribute("href")).toBe("#/chat/2/7/4");
    expect(screen.getByText("Beta · Trip")).toBeTruthy();
    const named = screen.getByText("Rome again").closest("a");
    expect(named?.textContent).toContain(
      `Alpha · ${t("shell.find.titleMatch")}`,
    );
    expect(named?.getAttribute("href")).toBe("#/chat/1/8");
    const asked = api.called("GET /search")[0].url.searchParams;
    expect(asked.get("q")).toBe("report");
    expect(asked.get("bot")).toBeNull();
    // the pages under the list stay where they were
    expect(
      screen.getByRole("link", { name: t("shell.views.outputs") }),
    ).toBeTruthy();
  });

  it("opening something puts the list back", async () => {
    const { close, move } = setup({ "GET /search": HITS });
    type("rome");
    fireEvent.click(await screen.findByText("go to Rome"));
    expect(box().value).toBe("");
    expect(close).toHaveBeenCalled();
    type("alp");
    move({ current: 1 });
    expect(box().value).toBe("");
    // the Bot that is open already: nothing moves, but the search is over
    type("alp");
    fireEvent.click(screen.getByRole("link", { name: "Alpha" }));
    expect(box().value).toBe("");
  });

  it("Enter opens the first one, but never what an older query found; Escape clears", async () => {
    setup({ "GET /search": HITS });
    type("alp");
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(window.location.hash).toBe("#/chat/1");
    type("rome");
    await screen.findByText("go to Rome");
    type("rome x");
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(window.location.hash).toBe("#/chat/1");
    type("rome");
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(window.location.hash).toBe("#/chat/2/7/4");
    fireEvent.keyDown(box(), { key: "Escape" });
    expect(box().value).toBe("");
  });

  it("inside a Bot's chat it searches that Bot until you pick all Bots", async () => {
    const { api } = setup(
      { "GET /search": { results: [] } },
      { current: 2, thread: 5 },
    );
    type("zz");
    await screen.findByText(t("shell.find.none"));
    const asked = (n: number) =>
      api.called("GET /search")[n].url.searchParams.get("bot");
    expect(asked(0)).toBe("2");
    fireEvent.click(
      screen.getByRole("radio", { name: t("shell.find.allBots") }),
    );
    await waitFor(() => expect(api.called("GET /search")).toHaveLength(2));
    expect(asked(1)).toBeNull();
  });

  it("an error from the server is said, not shown as nothing found", async () => {
    setup({ "GET /search": () => reply(500, { error: "index broken" }) });
    type("zz");
    await waitFor(() =>
      expect(document.querySelector(".found-none.error")).toBeTruthy(),
    );
    expect(screen.queryByText(t("shell.find.none"))).toBeNull();
  });
});

describe("a Bot's row", () => {
  it("says when, and what it is at when that matters more than its last words", () => {
    fakeApi({});
    const at = (need: "waiting" | "failed" | "running" | "unread") => ({
      last_line: `line ${need}`,
      last_active_ms: Date.now() - 5 * 60_000,
      state: { need, thread_id: 1 },
    });
    render(
      <Rail
        view=""
        bots={[
          bot(1, at("waiting")),
          bot(2, at("failed")),
          bot(3, at("running")),
          bot(4, at("unread")),
        ]}
        answering={{}}
        groups={[]}
        changed={() => {}}
        open={false}
        close={() => {}}
        onLoggedOut={() => {}}
      />,
    );
    const lines = [...document.querySelectorAll(".bot-row .last-line")];
    expect(new Set(lines.map((l) => l.textContent))).toEqual(
      new Set([
        t("shell.dot.waiting"),
        t("shell.dot.failed"),
        t("shell.dot.running"),
        "line unread",
      ]),
    );
    expect(screen.getAllByText(t("shell.ago.min", { n: 5 }))).toHaveLength(4);
  });
});

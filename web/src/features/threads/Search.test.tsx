import {
  cleanup,
  configure,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../shell/fixtures.testutil";
import { Search } from "./Search";

configure({ asyncUtilTimeout: 5000 });

const BOTS = [bot(1, { name: "Alpha" }), bot(2, { name: "Beta" })];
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
      thread_title: "",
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
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const open = () =>
  fireEvent.click(
    screen.getByRole("button", { name: t("threads.search.button") }),
  );
const box = () =>
  screen.getByLabelText(t("threads.search.label")) as HTMLInputElement;
const type = (v: string) => fireEvent.change(box(), { target: { value: v } });

describe("Search", () => {
  it("searches after typing and lists hits with Bot and thread", async () => {
    const api = fakeApi({ "GET /search": HITS });
    render(<Search bots={BOTS} close={() => {}} />);
    open();
    type("rome");
    await screen.findByText("go to Rome");
    expect(api.called("GET /search")[0].url.searchParams.get("q")).toBe("rome");
    expect(api.called("GET /search")[0].url.searchParams.get("bot")).toBeNull();
    expect(screen.getByText("Beta · Trip")).toBeTruthy();
    expect(screen.getByText(t("threads.search.titleMatch"))).toBeTruthy();
  });

  it("clicking a message hit opens it at its message and closes the rail", async () => {
    fakeApi({ "GET /search": HITS });
    const close = vi.fn();
    render(<Search bots={BOTS} close={close} />);
    open();
    type("rome");
    fireEvent.click(
      (await screen.findByText("go to Rome")).closest("button") as HTMLElement,
    );
    expect(window.location.hash).toBe("#/chat/2/7/4");
    expect(close).toHaveBeenCalled();
    expect(screen.queryByLabelText(t("threads.search.label"))).toBeNull();
  });

  it("a title hit opens the thread without a message", async () => {
    fakeApi({ "GET /search": HITS });
    render(<Search bots={BOTS} close={() => {}} />);
    open();
    type("x");
    fireEvent.click(
      (await screen.findByText(t("threads.search.titleMatch"))).closest(
        "button",
      ) as HTMLElement,
    );
    expect(window.location.hash).toBe("#/chat/1/8");
  });

  it("inside a Bot's chat it searches that Bot until you pick all Bots", async () => {
    window.location.hash = "#/chat/2";
    const api = fakeApi({ "GET /search": { results: [] } });
    render(<Search bots={BOTS} close={() => {}} />);
    open();
    type("a");
    await screen.findByText(t("threads.search.none"));
    expect(api.called("GET /search")[0].url.searchParams.get("bot")).toBe("2");
    fireEvent.click(
      screen.getByRole("radio", { name: t("threads.search.allBots") }),
    );
    await waitFor(() => expect(api.called("GET /search")).toHaveLength(2));
    expect(api.called("GET /search")[1].url.searchParams.get("bot")).toBeNull();
  });

  it("an error from the server shows in the results", async () => {
    fakeApi({ "GET /search": () => reply(500, { error: "index broken" }) });
    render(<Search bots={BOTS} close={() => {}} />);
    open();
    type("q");
    await waitFor(() =>
      expect(document.querySelector(".search-results .error")).toBeTruthy(),
    );
  });

  it("clear empties the query and hides results; Escape closes the panel", async () => {
    fakeApi({ "GET /search": HITS });
    render(<Search bots={BOTS} close={() => {}} />);
    open();
    type("rome");
    await screen.findByText("go to Rome");
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.search.clear") }),
    );
    expect(box().value).toBe("");
    expect(screen.queryByText("go to Rome")).toBeNull();
    fireEvent.keyDown(box(), { key: "Escape" });
    expect(screen.queryByLabelText(t("threads.search.label"))).toBeNull();
  });

  it("the search button toggles the panel", () => {
    fakeApi({});
    render(<Search bots={BOTS} close={() => {}} />);
    open();
    expect(box()).toBeTruthy();
    open();
    expect(screen.queryByLabelText(t("threads.search.label"))).toBeNull();
  });
});

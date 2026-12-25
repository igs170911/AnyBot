import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { FlowNode } from "../../lib/api/flows";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { cardText } from "./cardText";
import { setTrigger } from "./graphEdit";
import { byText } from "./runView";
import { oftenOf, ruleFor, WatchFields } from "./WatchFields";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const LAMP = { url: "https://shop.example/lamp", words: "NT$" };
const timer = { next_ms: 1, paused: false, paused_why: "", last_ms: null };
const looked = { ...LAMP, checked_ms: 1, changed_ms: null, why: "" };

const show = (watch = LAMP) => {
  const patch = vi.fn();
  render(
    <WatchFields
      flowId={3}
      watch={watch}
      rule={{ freq: "minutes", every: 60 }}
      patch={patch}
    />,
  );
  return patch;
};

describe("a trigger that watches a page", () => {
  it("is made with an hourly look and no address, and is kept when picked again", () => {
    const g = {
      nodes: [{ id: 1, x: 0, y: 0, type: "trigger", on: "manual" } as FlowNode],
      edges: [],
      notes: [],
    };
    const on = setTrigger(g, 1, "watch");
    expect(on.nodes[0]).toMatchObject({
      on: "watch",
      rule: { freq: "minutes", every: 60 },
      watch: { url: "", words: "" },
    });
    expect(setTrigger(on, 1, "watch").nodes[0]).toBe(on.nodes[0]);
    expect(cardText(on.nodes[0], [])).toMatchObject({
      title: "網頁有變化",
      sub: "還沒填網址",
    });
    expect(byText("watch", [])).toBe("網頁有變化");
  });

  it("reads every choice of how often back from its rule", () => {
    for (const o of [
      "every15",
      "every30",
      "every60",
      "every360",
      "every1440",
    ] as const)
      expect(oftenOf(ruleFor(o))).toBe(o);
    expect(oftenOf({ freq: "hours", every: 5 })).toBeNull();
    expect(oftenOf({ freq: "weeks", days: ["mo"] })).toBeNull();
  });

  it("hands on an address only when it is left, never half typed", async () => {
    fakeApi({ "GET /flows/:id/watch": { last: null, schedule: null } });
    const patch = show({ url: "", words: "" });
    const url = screen.getByRole("textbox", { name: "要盯的網址" });
    fireEvent.change(url, { target: { value: " https://shop.example " } });
    expect(patch).not.toHaveBeenCalled();
    fireEvent.blur(url);
    expect(patch).toHaveBeenCalledWith({
      watch: { url: "https://shop.example", words: "" },
    });
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "現在看一次" })
        .disabled,
    ).toBe(true);
  });

  it("asks until the first look is there, also when the timer has not taken the page yet", async () => {
    let asked = 0;
    fakeApi({
      "GET /flows/:id/watch": () =>
        ++asked < 2
          ? { last: null, schedule: null }
          : { last: looked, schedule: timer },
    });
    show();
    expect(
      await screen.findByText(/^上次看：/, {}, { timeout: 4500 }),
    ).toBeTruthy();
  });

  it("shows what the page has now, or why it cannot be read", async () => {
    let ok = true;
    const api = fakeApi({
      "GET /flows/:id/watch": { last: looked, schedule: timer },
      "POST /flows/watch/look": () =>
        ok
          ? { lines: ["NT$990"], total: 1 }
          : reply(400, {
              error: "",
              code: "flow_page_status",
              params: { status: 403 },
            }),
    });
    show();
    expect(await screen.findByText(/^上次看：/)).toBeTruthy();
    const look = screen.getByRole("button", { name: "現在看一次" });
    fireEvent.click(look);
    expect(await screen.findByText("NT$990")).toBeTruthy();
    expect(api.called("POST /flows/watch/look")[0].body).toEqual(LAMP);
    ok = false;
    fireEvent.click(look);
    expect(await screen.findByText(/403/)).toBeTruthy();
    expect(screen.queryByText("NT$990")).toBeNull();
  });

  it("keeps the look button when an address is left, so pressing it counts, and drops what another page showed", async () => {
    fakeApi({
      "GET /flows/:id/watch": { last: looked, schedule: timer },
      "POST /flows/watch/look": { lines: ["NT$990"], total: 1 },
    });
    const at = (watch: typeof LAMP) => (
      <WatchFields flowId={3} watch={watch} rule={undefined} patch={vi.fn()} />
    );
    const { rerender } = render(at(LAMP));
    const button = screen.getByRole("button", { name: "現在看一次" });
    fireEvent.click(button);
    await screen.findByText("NT$990");
    rerender(at({ ...LAMP, words: "" }));
    expect(screen.queryByText("NT$990")).toBeNull();
    expect(screen.getByRole("button", { name: "現在看一次" })).toBe(button);
  });

  it("says why it was paused and goes on", async () => {
    let paused = true;
    const api = fakeApi({
      "GET /flows/:id/watch": () => ({
        last: looked,
        schedule: { ...timer, paused, paused_why: paused ? "gone" : "" },
      }),
      "POST /flows/:id/resume": () => {
        paused = false;
        return { schedule: timer };
      },
    });
    show();
    expect(await screen.findByText("已暫停：gone")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "繼續盯" }));
    await waitFor(() => expect(screen.queryByText(/已暫停/)).toBeNull());
    expect(api.called("POST /flows/:id/resume")).toHaveLength(1);
  });
});

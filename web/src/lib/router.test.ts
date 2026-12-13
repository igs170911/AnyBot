import { describe, expect, it } from "vitest";
import { parseRoute } from "./router";

describe("router", () => {
  it("router_parses_hash_routes", () => {
    expect(parseRoute("")).toEqual({ page: "chat", view: "" });
    expect(parseRoute("#/")).toEqual({ page: "chat", view: "" });
    expect(parseRoute("#/memory")).toEqual({ page: "chat", view: "memory" });
    expect(parseRoute("#/automation/4")).toEqual({
      page: "chat",
      view: "automation",
      flow: 4,
    });
    // FR-wf-22: the canvas with a conversation beside it
    expect(parseRoute("#/automation/4/chat/2/9")).toEqual({
      page: "chat",
      view: "automation",
      flow: 4,
      beside: { bot: 2, thread: 9 },
    });
    expect(parseRoute("#/automation/4/chat/2")).toEqual({
      page: "chat",
      view: "automation",
      flow: 4,
    });
    expect(parseRoute("#/automation")).toEqual({
      page: "chat",
      view: "automation",
      flow: undefined,
    });
    expect(parseRoute("#/memory/7")).toEqual({
      page: "chat",
      view: "memory",
      note: 7,
    });
    expect(parseRoute("#/memory/map")).toEqual({
      page: "chat",
      view: "memory",
      memoryMap: [],
    });
    expect(parseRoute("#/memory/map/3,x,9")).toEqual({
      page: "chat",
      view: "memory",
      memoryMap: [3, 9],
    });
    expect(parseRoute("#/memory/bot/3")).toEqual({
      page: "chat",
      view: "memory",
      memoryBot: 3,
    });
    expect(parseRoute("#/chat/7")).toEqual({
      page: "chat",
      view: "chat",
      bot: 7,
      thread: undefined,
      seq: undefined,
    });
    expect(parseRoute("#/chat/7/12/345")).toEqual({
      page: "chat",
      view: "chat",
      bot: 7,
      thread: 12,
      seq: 345,
    });
    expect(parseRoute("#/chat/x/12")).toEqual({
      page: "chat",
      view: "chat",
      bot: undefined,
      thread: undefined,
      seq: undefined,
    });
    expect(parseRoute("#/chat/x").page).toBe("chat");
    expect(parseRoute("#/manage")).toEqual({ page: "manage", item: "bot" });
    expect(parseRoute("#/manage/system")).toEqual({
      page: "manage",
      item: "system",
    });
  });

  // FR-scr-14
  it("a_live_window_names_a_conversation_and_a_picture", () => {
    expect(parseRoute("#/live/5/browser")).toEqual({
      page: "chat",
      view: "live",
      live: { thread: 5, source: "browser" },
    });
    expect(
      (parseRoute("#/live/7/screen%3A2") as { live?: unknown }).live,
    ).toEqual({
      thread: 7,
      source: "screen:2",
    });
    expect(
      (parseRoute("#/live/x/browser") as { live?: unknown }).live,
    ).toBeUndefined();
  });
});

it("returns an expanded page to the exact conversation that opened it", () => {
  expect(parseRoute("#/pages/p_1/chat/1/7")).toMatchObject({
    pageId: "p_1",
    returnChat: "#/chat/1/7",
  });
  expect(parseRoute("#/pages/p_1/chat/bad/7")).not.toHaveProperty("returnChat");
});

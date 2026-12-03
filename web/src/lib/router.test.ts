import { describe, expect, it } from "vitest";
import { parseRoute } from "./router";

describe("router", () => {
  it("router_parses_hash_routes", () => {
    expect(parseRoute("")).toEqual({ page: "chat", view: "" });
    expect(parseRoute("#/")).toEqual({ page: "chat", view: "" });
    expect(parseRoute("#/memory")).toEqual({ page: "chat", view: "memory" });
    expect(parseRoute("#/memory/7")).toEqual({
      page: "chat",
      view: "memory",
      note: 7,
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
});

import { describe, expect, it } from "vitest";
import { parseRoute } from "./router";

describe("router", () => {
  it("router_parses_hash_routes", () => {
    expect(parseRoute("")).toEqual({ page: "chat", view: "" });
    expect(parseRoute("#/")).toEqual({ page: "chat", view: "" });
    expect(parseRoute("#/memory")).toEqual({ page: "chat", view: "memory" });
    expect(parseRoute("#/chat/7")).toEqual({
      page: "chat",
      view: "chat",
      bot: 7,
    });
    expect(parseRoute("#/chat/x").page).toBe("chat");
    expect(parseRoute("#/manage")).toEqual({ page: "manage", item: "bot" });
    expect(parseRoute("#/manage/system")).toEqual({
      page: "manage",
      item: "system",
    });
  });
});

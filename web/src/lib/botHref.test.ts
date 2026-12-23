import { describe, expect, it } from "vitest";
import { botHref } from "./botHref";

describe("botHref", () => {
  it("leads to the conversation the dot is about", () => {
    for (const need of ["waiting", "failed", "unread"] as const)
      expect(botHref({ id: 3, state: { need, thread_id: 7 } })).toBe(
        "#/chat/3/7",
      );
  });

  it("leads to the last conversation when nothing is asked of the person", () => {
    expect(botHref({ id: 3 })).toBe("#/chat/3");
    expect(botHref({ id: 3, state: { need: "running", thread_id: 7 } })).toBe(
      "#/chat/3",
    );
  });
});

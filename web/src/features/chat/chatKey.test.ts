import { describe, expect, it } from "vitest";
import { makeChatKey } from "./chatKey";

describe("makeChatKey", () => {
  it("keeps_the_view_when_the_latest_thread_is_found", () => {
    const key = makeChatKey();
    const first = key(1);
    expect(key(1, 7)).toBe(first);
    expect(key(1, 7)).toBe(first);
  });

  it("makes_a_new_view_for_another_thread_or_bot", () => {
    const key = makeChatKey();
    const a = key(1, 7);
    expect(key(1, 8)).not.toBe(a);
    expect(key(2)).not.toBe(key(1, 8));
  });
});

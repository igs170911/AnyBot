import { describe, expect, it } from "vitest";
import type { Bot } from "../../lib/api";
import { lastOpened } from "./lastBot";

const bots = [
  { id: 1, kind: "bot" },
  { id: 2, kind: "group" },
] as Bot[];

describe("lastOpened", () => {
  // FR-bot-4
  it("each_device_goes_back_to_its_last_bot_only_if_it_still_exists", () => {
    expect(lastOpened(1, bots)).toBe(1);
    expect(lastOpened(0, bots)).toBeNull();
    expect(lastOpened(7, bots)).toBeNull();
    expect(lastOpened(2, bots)).toBeNull();
    expect(lastOpened("1", bots)).toBeNull();
  });
});

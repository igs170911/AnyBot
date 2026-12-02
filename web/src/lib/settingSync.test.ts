import { describe, expect, it } from "vitest";
import { changeOf, touchesBot } from "./settingSync";

const bot = (key: string, scope: string, owner = "") => ({
  key,
  scope,
  owner,
});

describe("changeOf", () => {
  // FR-set-6
  it("reads a setting.changed event and ignores the rest", () => {
    const body = { key: "a.b", scope: "system", owner: "" };
    expect(changeOf({ kind: "setting.changed", body })).toEqual(body);
    expect(changeOf({ kind: "chat.user", body })).toBeNull();
    expect(changeOf({ kind: "setting.changed", body: null })).toBeNull();
    expect(changeOf({ kind: "setting.changed", body: {} })).toBeNull();
  });
});

describe("touchesBot", () => {
  it("is true for the Bot's own value and for the shared default", () => {
    expect(touchesBot(bot("bot.max_steps", "bot", "3"), "3")).toBe(true);
    expect(touchesBot(bot("bot.max_steps", "default"), "3")).toBe(true);
    expect(touchesBot(bot("bot.max_steps", "default"), "default")).toBe(true);
  });
  it("is false for another Bot or another kind of setting", () => {
    expect(touchesBot(bot("bot.max_steps", "bot", "4"), "3")).toBe(false);
    expect(touchesBot(bot("bot.max_steps", "bot", "3"), "default")).toBe(false);
    expect(touchesBot(bot("appearance.theme", "system"), "3")).toBe(false);
  });
});

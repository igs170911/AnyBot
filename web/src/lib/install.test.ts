import { describe, expect, it } from "vitest";
import {
  cardVisible,
  type InstallEnv,
  installState,
  menuVisible,
  sniff,
} from "./install";

const base: InstallEnv = {
  secure: true,
  standalone: false,
  hasPrompt: false,
  ios: false,
  desktopSafari: false,
};
const env = (o: Partial<InstallEnv>) => installState({ ...base, ...o });

describe("installState", () => {
  it("plain http cannot install, whatever the browser says", () => {
    expect(env({ secure: false })).toBe("needs-https");
    expect(env({ secure: false, hasPrompt: true, ios: true })).toBe(
      "needs-https",
    );
  });

  it("an installed app offers nothing", () => {
    expect(env({ standalone: true, hasPrompt: true })).toBe("installed");
    expect(env({ standalone: true, secure: false })).toBe("installed");
  });

  it("Chrome with a stashed prompt installs on one click", () => {
    expect(env({ hasPrompt: true })).toBe("prompt");
  });

  it("iOS and desktop Safari get instructions", () => {
    expect(env({ ios: true })).toBe("ios");
    expect(env({ desktopSafari: true })).toBe("safari");
  });

  it("another browser without a prompt is manual", () => {
    expect(env({})).toBe("manual");
  });
});

describe("what shows", () => {
  it("the card needs a way to help and stays closed once closed", () => {
    expect(cardVisible("prompt", false)).toBe(true);
    expect(cardVisible("ios", false)).toBe(true);
    expect(cardVisible("safari", false)).toBe(true);
    expect(cardVisible("prompt", true)).toBe(false);
    expect(cardVisible("needs-https", false)).toBe(false);
    expect(cardVisible("manual", false)).toBe(false);
    expect(cardVisible("installed", false)).toBe(false);
  });

  it("the menu entry shows unless installed", () => {
    expect(menuVisible("installed")).toBe(false);
    for (const s of [
      "needs-https",
      "prompt",
      "ios",
      "safari",
      "manual",
    ] as const)
      expect(menuVisible(s)).toBe(true);
  });
});

describe("sniff", () => {
  const iphone =
    "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) Safari/605";
  const mac =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Version/17 Safari/605";
  const chrome = `${mac} Chrome/120 Safari/537`;
  it("tells iPhone, iPad in desktop mode, Mac Safari and Mac Chrome apart", () => {
    expect(sniff(iphone, "iPhone", 5)).toEqual({
      ios: true,
      desktopSafari: false,
    });
    expect(sniff(mac, "MacIntel", 5).ios).toBe(true);
    expect(sniff(mac, "MacIntel", 0)).toEqual({
      ios: false,
      desktopSafari: true,
    });
    expect(sniff(chrome, "MacIntel", 0)).toEqual({
      ios: false,
      desktopSafari: false,
    });
  });
});

import { describe, expect, it, vi } from "vitest";
import {
  createSoundGate,
  deviceLabel,
  type NotifyEnv,
  notifyState,
  stateLabel,
  tabTitle,
} from "./notifyCore";

const base: NotifyEnv = {
  secure: true,
  ios: false,
  standalone: false,
  supported: true,
  permission: "default",
  subscribed: false,
};

describe("notifyState", () => {
  it("asks for https on plain http", () => {
    expect(notifyState({ ...base, secure: false })).toBe("http");
  });
  it("sends an iPhone to the home screen first", () => {
    expect(notifyState({ ...base, ios: true })).toBe("ios-install");
    expect(notifyState({ ...base, ios: true, standalone: true })).toBe("off");
  });
  it("reports a browser without push", () => {
    expect(notifyState({ ...base, supported: false })).toBe("unsupported");
  });
  it("reports a blocked permission", () => {
    expect(notifyState({ ...base, permission: "denied" })).toBe("blocked");
  });
  it("is on only with permission and a saved subscription", () => {
    expect(notifyState({ ...base, permission: "granted" })).toBe("off");
    expect(
      notifyState({ ...base, permission: "granted", subscribed: true }),
    ).toBe("on");
    expect(notifyState({ ...base, subscribed: true })).toBe("off");
  });
  it("labels the menu entry", () => {
    expect(stateLabel("on")).toBe("已開啟");
    expect(stateLabel("blocked")).toBe("關閉");
  });
});

describe("tabTitle", () => {
  it("puts the count in front, and nothing for zero", () => {
    expect(tabTitle("AnyBot", 0)).toBe("AnyBot");
    expect(tabTitle("AnyBot", 3)).toBe("(3) AnyBot");
    expect(tabTitle("AnyBot", 250)).toBe("(99+) AnyBot");
  });
});

describe("createSoundGate", () => {
  it("plays once for replies within a second", () => {
    const play = vi.fn();
    const gate = createSoundGate(play);
    expect(gate(1000)).toBe(true);
    expect(gate(1400)).toBe(false);
    expect(gate(1999)).toBe(false);
    expect(play).toHaveBeenCalledTimes(1);
    expect(gate(2000)).toBe(true);
    expect(play).toHaveBeenCalledTimes(2);
  });
});

describe("deviceLabel", () => {
  it("names the system and browser", () => {
    const mac =
      "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/120 Safari/537.36";
    expect(deviceLabel(mac, true)).toBe("Mac · Chrome（已安裝成 App）");
    expect(deviceLabel(mac, false)).toBe("Mac · Chrome");
  });
});

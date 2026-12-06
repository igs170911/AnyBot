import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { NotifyState } from "../lib/notifyCore";
import type { Notify } from "../lib/useNotify";
import { NotifyDialog } from "./NotifyDialog";

afterEach(cleanup);

function fake(state: NotifyState, extra: Partial<Notify> = {}): Notify {
  return {
    state,
    kinds: { done: true, ask: true, approve: true },
    busy: false,
    message: "",
    toggle: vi.fn(() => Promise.resolve()),
    setKind: vi.fn(() => Promise.resolve()),
    sendTest: vi.fn(() => Promise.resolve()),
    env: {
      secure: state !== "http",
      ios: state === "ios-install",
      standalone: false,
      supported: true,
      permission: "default",
      subscribed: state === "on",
    },
    ...extra,
  };
}

const open = (n: Notify) =>
  render(<NotifyDialog notify={n} close={() => {}} />);
const sw = () => screen.getByRole("switch", { name: "在這台裝置跳系統通知" });

describe("NotifyDialog", () => {
  it("on: switch is on, kinds and test are usable, 等你核准 is greyed", () => {
    open(fake("on"));
    expect(sw().getAttribute("aria-checked")).toBe("true");
    expect(
      (screen.getByLabelText(/Bot 問你問題/) as HTMLInputElement).disabled,
    ).toBe(false);
    expect(
      (screen.getByLabelText(/等你核准/) as HTMLInputElement).disabled,
    ).toBe(true);
    expect(
      (
        screen.getByRole("button", {
          name: /送一則測試通知/,
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(false);
    expect(screen.getByText(/Bot 要做的事需要你允許時才跳/)).toBeTruthy();
  });

  it("off: a click turns it on; kinds and test are disabled", () => {
    const n = fake("off");
    open(n);
    expect(sw().getAttribute("aria-checked")).toBe("false");
    expect(
      (
        screen.getByRole("button", {
          name: /送一則測試通知/,
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
    fireEvent.click(sw());
    expect(n.toggle).toHaveBeenCalledWith(true);
  });

  it("http: asks for https and does not switch", () => {
    const n = fake("http");
    open(n);
    expect(screen.getByText(/請打開 https/)).toBeTruthy();
    fireEvent.click(sw());
    expect(n.toggle).not.toHaveBeenCalled();
  });

  it("desktop app (#250): always on, nothing to switch, the test goes through the app", () => {
    const n = fake("app", { kinds: { done: false, ask: true, approve: true } });
    open(n);
    expect(screen.getByText(/桌面 App 直接跳系統通知/)).toBeTruthy();
    expect(sw().getAttribute("aria-checked")).toBe("true");
    expect((sw() as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(sw());
    expect(n.toggle).not.toHaveBeenCalled();
    const done = screen.getByLabelText(/Bot 做完一件事/) as HTMLInputElement;
    expect(done.disabled).toBe(true);
    const test = screen.getByRole("button", { name: /送一則測試通知/ });
    fireEvent.click(test);
    expect(n.sendTest).toHaveBeenCalled();
    expect(screen.queryByText(/Apple／Google/)).toBeNull();
    expect(screen.queryByText("AnyBot 關掉也收得到")).toBeNull();
  });

  it("iOS not installed: says to add to the home screen first", () => {
    open(fake("ios-install"));
    expect(
      screen.getByText(/iPhone 要先加入主畫面（iOS 16.4 以上）/),
    ).toBeTruthy();
  });

  it("blocked: explains how to unblock", () => {
    open(fake("blocked"));
    expect(screen.getByText(/瀏覽器擋住了通知/)).toBeTruthy();
  });

  // FR-set-15
  it("toggling a kind reports it", () => {
    const n = fake("on");
    open(n);
    fireEvent.click(screen.getByLabelText(/Bot 問你問題/));
    expect(n.setKind).toHaveBeenCalledWith("ask", false);
  });

  // one place per setting: the tab's sound is on 管理 › 系統 › 通知
  it("has_no_sound_switch_or_preview_of_its_own", () => {
    open(fake("on"));
    expect(screen.queryByRole("button", { name: "試聽提示音" })).toBeNull();
    expect(screen.getAllByRole("switch")).toHaveLength(4);
  });
});

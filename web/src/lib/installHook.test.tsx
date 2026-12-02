import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

async function load(env: {
  secure?: boolean;
  standalone?: boolean;
  ua?: string;
}) {
  vi.resetModules();
  vi.stubGlobal("isSecureContext", env.secure ?? true);
  vi.stubGlobal("matchMedia", () => ({ matches: env.standalone ?? false }));
  vi.stubGlobal("navigator", {
    userAgent: env.ua ?? "Mozilla Firefox",
    platform: "Linux",
    maxTouchPoints: 0,
  });
  return await import("./install");
}

beforeEach(() => localStorage.clear());
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function promptEvent() {
  const e = new Event("beforeinstallprompt", { cancelable: true }) as Event & {
    prompt: ReturnType<typeof vi.fn>;
    userChoice: Promise<{ outcome: string }>;
  };
  e.prompt = vi.fn().mockResolvedValue(undefined);
  e.userChoice = Promise.resolve({ outcome: "accepted" });
  return e;
}

describe("useInstall", () => {
  it("plain_http_shows_the_menu_and_opens_the_https_dialog", async () => {
    const m = await load({ secure: false });
    const { result } = renderHook(() => m.useInstall());
    expect(result.current.state).toBe("needs-https");
    expect(result.current.showCard).toBe(false);
    expect(result.current.showMenu).toBe(true);
    await act(() => result.current.start());
    expect(result.current.dialog).toBe("https");
    act(() => result.current.closeDialog());
    expect(result.current.dialog).toBeNull();
  });

  it("a_standalone_app_offers_nothing", async () => {
    const m = await load({ standalone: true });
    const { result } = renderHook(() => m.useInstall());
    expect(result.current.state).toBe("installed");
    expect(result.current.showMenu).toBe(false);
    expect(m.isStandalone()).toBe(true);
  });

  it("the_browser_prompt_is_kept_and_used_on_start_then_appinstalled_wins", async () => {
    const m = await load({});
    const { result } = renderHook(() => m.useInstall());
    expect(result.current.state).toBe("manual");
    const ev = promptEvent();
    act(() => {
      window.dispatchEvent(ev);
    });
    expect(ev.defaultPrevented).toBe(true);
    expect(result.current.state).toBe("prompt");
    expect(result.current.showCard).toBe(true);
    await act(() => result.current.start());
    expect(ev.prompt).toHaveBeenCalledTimes(1);
    expect(result.current.state).toBe("manual");
    act(() => {
      window.dispatchEvent(new Event("appinstalled"));
    });
    expect(result.current.state).toBe("installed");
  });

  it("an_iphone_gets_the_ios_dialog", async () => {
    const m = await load({ ua: "Mozilla iPhone Safari" });
    const { result } = renderHook(() => m.useInstall());
    expect(result.current.state).toBe("ios");
    await act(() => result.current.start());
    expect(result.current.dialog).toBe("ios");
  });

  it("closing_the_card_is_remembered_across_mounts", async () => {
    const m = await load({ ua: "Mozilla iPhone Safari" });
    const first = renderHook(() => m.useInstall());
    expect(first.result.current.showCard).toBe(true);
    act(() => first.result.current.closeCard());
    expect(first.result.current.showCard).toBe(false);
    expect(localStorage.getItem("anybot.installCard.closed")).toBe("1");
    const second = renderHook(() => m.useInstall());
    expect(second.result.current.showCard).toBe(false);
    expect(second.result.current.showMenu).toBe(true);
  });

  it("works_when_storage_throws", async () => {
    const m = await load({ ua: "Mozilla iPhone Safari" });
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    const { result } = renderHook(() => m.useInstall());
    expect(result.current.showCard).toBe(true);
    act(() => result.current.closeCard());
    expect(result.current.showCard).toBe(false);
    vi.restoreAllMocks();
  });
});

import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ownsAllKeys, useFullscreen } from "./useFullscreen";

const box = document.createElement("div");

function browser(has: { full: boolean; secure: boolean; lock?: () => void }) {
  let shown: Element | null = null;
  const show = async (el: Element | null) => {
    shown = el;
    document.dispatchEvent(new Event("fullscreenchange"));
  };
  const define = (on: object, name: string, get: () => unknown) =>
    Object.defineProperty(on, name, { configurable: true, get });
  define(document, "fullscreenEnabled", () => has.full);
  define(document, "fullscreenElement", () => shown);
  define(document, "exitFullscreen", () => () => show(null));
  define(box, "requestFullscreen", () => () => show(box));
  define(window, "isSecureContext", () => has.secure);
  define(navigator, "keyboard", () => (has.lock ? { lock: has.lock } : null));
}

const used = () => renderHook(() => useFullscreen({ current: box })).result;

afterEach(() => {
  for (const name of [
    "fullscreenEnabled",
    "fullscreenElement",
    "exitFullscreen",
  ])
    Reflect.deleteProperty(document, name);
  Reflect.deleteProperty(window, "isSecureContext");
  Reflect.deleteProperty(navigator, "keyboard");
});

describe("useFullscreen", () => {
  it("covers_the_screen_and_takes_every_key_where_the_page_is_https", async () => {
    const lock = vi.fn();
    browser({ full: true, secure: true, lock });
    const full = used();
    expect(full.current).toMatchObject({ on: false, can: true });
    await act(() => full.current.enter());
    expect(full.current.on).toBe(true);
    expect(lock).toHaveBeenCalledTimes(1);
    expect(ownsAllKeys()).toBe(true);
    act(() => full.current.leave());
    expect(full.current.on).toBe(false);
    expect(ownsAllKeys()).toBe(false);
  });

  it("over_http_it_still_covers_the_screen_and_leaves_the_systems_keys_alone", async () => {
    const lock = vi.fn();
    browser({ full: true, secure: false, lock });
    const full = used();
    await act(() => full.current.enter());
    expect(full.current.on).toBe(true);
    expect(lock).not.toHaveBeenCalled();
    expect(ownsAllKeys()).toBe(false);
  });

  it("says_so_where_a_browser_has_no_full_screen", () => {
    browser({ full: false, secure: true });
    expect(used().current.can).toBe(false);
  });
});

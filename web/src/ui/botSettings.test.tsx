import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setLang } from "../i18n";
import type { ServerEvent } from "../lib/api";
import { fakeApi, reply } from "../lib/fakeApi.testutil";

let tap: (e: ServerEvent) => void = () => {};
vi.mock("../lib/eventStream", () => ({
  onServerEvent: (fn: (e: ServerEvent) => void) => {
    tap = fn;
    return () => {};
  },
}));

import { ADVANCED, useBotSettings } from "./botSettings";
import { currentToasts, resetToasts } from "./toastStore";

afterEach(() => {
  cleanup();
  resetToasts();
  setLang("zh-TW");
  vi.unstubAllGlobals();
});

describe("ADVANCED rows", () => {
  it("label_follows_the_language_and_kinds_are_set", () => {
    const row = ADVANCED.find((r) => r.key === "bot.max_steps");
    const zh = row?.label;
    setLang("en");
    expect(row?.label).not.toBe(zh);
    const stuck = ADVANCED.find((r) => r.key === "bot.stuck_action");
    expect(
      stuck?.kind.type === "choice" && stuck.kind.options.map((o) => o.value),
    ).toEqual(["ask", "switch", "stop"]);
    expect(ADVANCED.map((r) => r.kind.type)).toContain("bool");
    for (const r of ADVANCED) expect(r.label).toBeTruthy();
    if (stuck?.kind.type === "choice")
      for (const o of stuck.kind.options) expect(o.label).toBeTruthy();
  });
});

describe("useBotSettings", () => {
  const initial = { "bot.max_steps": { value: 10, source: "default" } };

  it("loads_the_settings_of_one_bot", async () => {
    const api = fakeApi({ "GET /settings": { settings: initial } });
    const { result } = renderHook(() => useBotSettings("7"));
    await waitFor(() => expect(result.current.settings).toEqual(initial));
    expect(api.calls[0].url.search).toBe("?bot=7");
  });

  it("a_load_failure_sets_the_error", async () => {
    fakeApi({ "GET /settings": () => reply(500, {}) });
    const { result } = renderHook(() => useBotSettings("7"));
    await waitFor(() => expect(result.current.error).not.toBe(""));
    expect(result.current.settings).toBeNull();
  });

  it("set_puts_the_value_and_shows_what_the_server_returned", async () => {
    const api = fakeApi({
      "GET /settings": { settings: initial },
      "PUT /settings/:key": { value: 20, source: "bot" },
    });
    const { result } = renderHook(() => useBotSettings("7"));
    await waitFor(() => expect(result.current.settings).not.toBeNull());
    await act(() => result.current.set("bot.max_steps", 20, "步數"));
    expect(api.called("PUT /settings/:key")[0].body).toEqual({ value: 20 });
    expect(result.current.settings?.["bot.max_steps"]).toEqual({
      value: 20,
      source: "bot",
    });
    expect(currentToasts()[0].text).toContain("步數");
  });

  it("reset_deletes_the_bots_own_value", async () => {
    const api = fakeApi({
      "GET /settings": { settings: initial },
      "DELETE /settings/:key": { value: 10, source: "default" },
    });
    const { result } = renderHook(() => useBotSettings("default"));
    await waitFor(() => expect(result.current.settings).not.toBeNull());
    await act(() => result.current.reset("bot.max_steps"));
    expect(api.called("DELETE /settings/:key")[0].url.search).toBe(
      "?bot=default",
    );
  });

  it("a_failed_save_keeps_the_old_value_and_toasts", async () => {
    fakeApi({
      "GET /settings": { settings: initial },
      "PUT /settings/:key": () => reply(400, { error: "太大" }),
    });
    const { result } = renderHook(() => useBotSettings("7"));
    await waitFor(() => expect(result.current.settings).not.toBeNull());
    await act(() => result.current.set("bot.max_steps", 999999));
    expect(result.current.settings).toEqual(initial);
    expect(currentToasts()[0].kind).toBe("error");
  });

  it("reloads_when_another_device_changes_a_bot_setting_of_this_bot", async () => {
    let n = 0;
    const api = fakeApi({
      "GET /settings": () => ({ settings: { k: { value: ++n, source: "x" } } }),
    });
    const { result } = renderHook(() => useBotSettings("7"));
    await waitFor(() => expect(result.current.settings).not.toBeNull());
    act(() =>
      tap({
        kind: "setting.changed",
        body: { key: "bot.x", scope: "bot", owner: "7" },
      } as ServerEvent),
    );
    await waitFor(() => expect(api.called("GET /settings")).toHaveLength(2));
    act(() =>
      tap({
        kind: "setting.changed",
        body: { key: "bot.x", scope: "bot", owner: "8" },
      } as ServerEvent),
    );
    expect(api.called("GET /settings")).toHaveLength(2);
  });
});

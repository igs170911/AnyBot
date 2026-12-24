//! The levels of 能做什麼 follow what changed elsewhere, and say so when a change was refused.
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { type Key, t } from "../i18n";
import { emit } from "../lib/events.testutil";
import { fakeApi, reply } from "../lib/fakeApi.testutil";
import { currentToasts, resetToasts } from "./toastStore";

vi.mock(
  "../lib/eventStream",
  async () => (await import("../lib/events.testutil")).eventStreamMock,
);

import { AbilityCards } from "./AbilityCards";

afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

const LEVELS = {
  files: ["off", "read", "workspace", "develop"],
  browser: ["off", "read", "interact"],
  screen: ["off", "look", "operate"],
  manage: ["off", "on"],
};
const cap = (id: keyof typeof LEVELS, level: string, mismatch?: string) => ({
  id,
  setting_key: `bot.tools.${id}`,
  tool_enabled: level !== "off",
  level,
  levels: LEVELS[id],
  allow_rules: 1,
  aligned: !mismatch,
  mismatch: mismatch ?? null,
});

const group = (what: string) => screen.getByRole("group", { name: what });
const picked = (what: string) =>
  within(group(what))
    .getAllByRole("radio")
    .filter((r) => (r as HTMLInputElement).checked)
    .map((r) => r.closest("label")?.textContent);

function open(caps: ReturnType<typeof cap>[]) {
  const api = fakeApi({ "GET /gate/capabilities": { capabilities: caps } });
  render(<AbilityCards settings={{}} set={vi.fn()} capBot={3} />);
  return api;
}

describe("ability levels", () => {
  it("names every level of files, browser and screen; 管理 AnyBot has only its switch", async () => {
    open([
      cap("files", "develop"),
      cap("browser", "interact"),
      cap("screen", "look"),
      cap("manage", "on"),
    ]);
    await screen.findByRole("group", { name: "檔案與指令 權限" });
    expect(group("檔案與指令 權限").textContent).toBe(
      "檔案與指令 權限關閉唯讀工作區開發",
    );
    expect(group("瀏覽器 權限").textContent).toBe("瀏覽器 權限關閉唯讀互動");
    expect(group("螢幕 權限").textContent).toBe("螢幕 權限關閉只看操作");
    expect(
      screen.queryByRole("group", { name: "管理 AnyBot 權限" }),
    ).toBeNull();
    expect(picked("瀏覽器 權限")).toEqual(["互動"]);
  });

  it("says in plain words what each chosen level lets the Bot do, only while the rules decide", async () => {
    const caps = [
      cap("files", "off"),
      cap("browser", "interact"),
      cap("screen", "look"),
    ];
    open(caps);
    await screen.findByText(t("ui.ability.say.files_off"));
    expect(screen.getByText(t("ui.ability.say.browser_interact"))).toBeTruthy();
    expect(screen.getByText(t("ui.ability.say.screen_look"))).toBeTruthy();
    cleanup();
    // 「全部放行」: 「會先問你」 would not be true; what is off stays off
    fakeApi({ "GET /gate/capabilities": { capabilities: caps } });
    render(
      <AbilityCards
        settings={{
          "bot.permission_mode": { value: "allow_all", source: "bot" },
        }}
        set={vi.fn()}
        capBot={3}
      />,
    );
    await screen.findByText(t("ui.ability.say.files_off"));
    expect(screen.queryByText(t("ui.ability.say.screen_look"))).toBeNull();
  });

  it("every level of every ability has its words", () => {
    for (const id of ["files", "browser", "screen"] as const)
      for (const level of LEVELS[id]) {
        const key = `ui.ability.say.${id}_${level}`;
        expect(t(key as Key)).not.toBe(key);
      }
  });

  it("a tool is set in one place: its level; only 管理 AnyBot is a switch", async () => {
    open([
      cap("files", "develop"),
      cap("browser", "read"),
      cap("manage", "on"),
    ]);
    await screen.findByRole("group", { name: "檔案與指令 權限" });
    expect(
      screen.getAllByRole("switch").map((s) => s.getAttribute("aria-label")),
    ).toEqual(["管理 AnyBot"]);
  });

  it("levels that cannot be read say so, and 重試 reads them again", async () => {
    const api = fakeApi({
      "GET /gate/capabilities": () => reply(500, { error: "x" }),
    });
    render(<AbilityCards settings={{}} set={vi.fn()} capBot={3} />);
    expect(await screen.findByText("讀不到能做什麼")).toBeTruthy();
    api.on("GET /gate/capabilities", () => ({
      capabilities: [cap("browser", "read")],
    }));
    fireEvent.click(screen.getByRole("button", { name: "重試" }));
    await waitFor(() => expect(picked("瀏覽器 權限")).toEqual(["唯讀"]));
    expect(screen.queryByText("讀不到能做什麼")).toBeNull();
  });

  it("a rule or switch changed in another tab shows here; another Bot's change does not ask again", async () => {
    const api = open([cap("browser", "read")]);
    await waitFor(() => expect(picked("瀏覽器 權限")).toEqual(["唯讀"]));
    api.on("GET /gate/capabilities", () => ({
      capabilities: [cap("browser", "interact")],
    }));
    act(() => emit("gate.rules_changed", { bot_id: 4 }));
    act(() => emit("chat.user", { bot_id: 3 }));
    expect(api.called("GET /gate/capabilities")).toHaveLength(1);
    act(() => emit("gate.rules_changed", { bot_id: 3 }));
    await waitFor(() => expect(picked("瀏覽器 權限")).toEqual(["互動"]));
    api.on("GET /gate/capabilities", () => ({
      capabilities: [cap("browser", "off")],
    }));
    act(() => emit("setting.changed", { bot_id: 3 }));
    await waitFor(() => expect(picked("瀏覽器 權限")).toEqual(["關閉"]));
  });

  it("a tool that is on with no rule says so, and lining it up sends the same level", async () => {
    const api = open([cap("browser", "read", "tool_on_no_rules")]);
    expect(
      await screen.findByText("工具已開，但缺少對應的允許規則"),
    ).toBeTruthy();
    api.on("PUT /gate/capabilities", () => ({
      capabilities: [cap("browser", "read")],
    }));
    fireEvent.click(screen.getByRole("button", { name: "一鍵對齊" }));
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "一鍵對齊" })).toBeNull(),
    );
    expect(api.called("PUT /gate/capabilities")[0].body).toEqual({
      bot: 3,
      capability: "browser",
      level: "read",
    });
  });

  it("a level the server refuses stays where it was, with the reason", async () => {
    const api = open([cap("screen", "look")]);
    await waitFor(() => expect(picked("螢幕 權限")).toEqual(["只看"]));
    api.on("PUT /gate/capabilities", () => reply(500, { error: "寫不進去" }));
    fireEvent.click(within(group("螢幕 權限")).getByLabelText("操作"));
    await waitFor(() => expect(currentToasts()[0]?.text).toContain("寫不進去"));
    expect(picked("螢幕 權限")).toEqual(["只看"]);
  });
});

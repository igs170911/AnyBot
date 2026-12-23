import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { fakeApi } from "../lib/fakeApi.testutil";
import { AbilityCards, ToolToggles } from "./AbilityCards";
import { resetToasts } from "./toastStore";

afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});
const on = { value: true, source: "bot" };

describe("ToolToggles", () => {
  it("each_switch_reflects_its_setting_and_sets_the_opposite_with_a_toast_text", () => {
    const set = vi.fn();
    render(<ToolToggles settings={{ "bot.tools.files": on }} set={set} />);
    const files = screen.getByRole("switch", { name: t("ui.ability.files") });
    expect(files.getAttribute("aria-checked")).toBe("true");
    // FR-bot-16: the browser has its own switch; the screen stays a socket, not drawn
    const browser = screen.getByRole("switch", {
      name: t("ui.ability.browser"),
    });
    expect(browser.getAttribute("aria-checked")).toBe("false");
    // the switch for changing AnyBot itself is off until it is turned on
    const manage = screen.getByRole("switch", { name: t("ui.ability.manage") });
    expect(manage.getAttribute("aria-checked")).toBe("false");
    fireEvent.click(manage);
    expect(set).toHaveBeenLastCalledWith(
      "bot.tools.manage",
      true,
      t("ui.ability.toggledOn", { label: t("ui.ability.manage") }),
    );
    expect(screen.getAllByRole("switch")).toHaveLength(3);
    fireEvent.click(files);
    expect(set).toHaveBeenLastCalledWith(
      "bot.tools.files",
      false,
      t("ui.ability.toggledOff", { label: t("ui.ability.files") }),
    );
  });
});

describe("AbilityCards", () => {
  it("permission_mode_defaults_to_rules_and_choosing_another_sets_it", () => {
    const set = vi.fn();
    render(<AbilityCards settings={{}} set={set} />);
    const radio = (name: string) =>
      screen.getByRole("radio", { name }) as HTMLInputElement;
    expect(radio(t("ui.ability.rules")).checked).toBe(true);
    fireEvent.click(radio(t("ui.ability.allowAll")));
    expect(set).toHaveBeenCalledWith("bot.permission_mode", "allow_all");
  });

  it("says_what_allow_all_means_right_under_the_choice", () => {
    const mode = (value: string) => (
      <AbilityCards
        settings={{ "bot.permission_mode": { value, source: "bot" } }}
        set={vi.fn()}
      />
    );
    const { rerender } = render(mode("rules"));
    const warning = () => screen.queryByText(t("gate.rules.modeAllowAll"));
    expect(warning()).toBeNull();
    rerender(mode("allow_all"));
    expect(warning()).not.toBeNull();
  });

  it("shows_the_stored_mode", () => {
    render(
      <AbilityCards
        settings={{
          "bot.permission_mode": { value: "ask_all", source: "bot" },
        }}
        set={vi.fn()}
      />,
    );
    expect(
      (
        screen.getByRole("radio", {
          name: t("ui.ability.askAll"),
        }) as HTMLInputElement
      ).checked,
    ).toBe(true);
  });

  it("loads_capability_levels_updates_atomically_and_offers_one_click_align", async () => {
    const initial = [
      {
        id: "files",
        setting_key: "bot.tools.files",
        tool_enabled: true,
        level: "workspace",
        levels: ["off", "read", "workspace", "develop"],
        allow_rules: 3,
        aligned: false,
        mismatch: "delete_blocked_by_wildcard_ask",
      },
      {
        id: "screen",
        setting_key: "bot.tools.screen",
        tool_enabled: true,
        level: "look",
        levels: ["off", "look", "operate"],
        allow_rules: 1,
        aligned: true,
        mismatch: null,
      },
    ];
    const api = fakeApi({
      "GET /gate/capabilities": { capabilities: initial },
      "PUT /gate/capabilities": (b: unknown) => {
        const body = b as { capability: string; level: string };
        return {
          capabilities: initial.map((c) =>
            c.id === body.capability
              ? { ...c, level: body.level, aligned: true, mismatch: null }
              : c,
          ),
        };
      },
    });
    render(<AbilityCards settings={{}} set={vi.fn()} capBot={3} />);
    expect(
      await screen.findByText(t("ui.ability.mismatchDeleteAsk")),
    ).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: t("ui.ability.align") }),
    );
    await waitFor(() =>
      expect(api.called("PUT /gate/capabilities")).toHaveLength(1),
    );
    expect(api.called("PUT /gate/capabilities")[0]?.body).toEqual({
      bot: 3,
      capability: "files",
      level: "workspace",
    });
    fireEvent.click(
      screen.getByRole("radio", { name: t("ui.ability.levelDevelop") }),
    );
    await waitFor(() =>
      expect(api.called("PUT /gate/capabilities")).toHaveLength(2),
    );
    expect(api.called("PUT /gate/capabilities")[1]?.body).toEqual({
      bot: 3,
      capability: "files",
      level: "develop",
    });
  });
});

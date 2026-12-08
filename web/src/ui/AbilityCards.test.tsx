import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { AbilityCards, ToolToggles } from "./AbilityCards";

afterEach(cleanup);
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
});

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { ModelPicker } from "./ModelPicker";
import { provider } from "./provider.testutil";

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const providers = [
  provider(),
  provider({
    id: 2,
    name: "Local",
    locality: "local",
    base_url: "http://localhost:11434",
    models: ["llama"],
  }),
  provider({ id: 3, name: "Claude Code", mode: "agent", models: ["opus"] }),
];

function setup(value: { provider_id: number; model: string } | null = null) {
  const onPick = vi.fn();
  const onManual = vi.fn();
  render(
    <ModelPicker
      label="main"
      providers={providers}
      value={value && { ...value, thinking: "auto" }}
      onPick={onPick}
      onManual={onManual}
    />,
  );
  return { onPick, onManual };
}
const button = () => screen.getByRole("button", { name: "main" });
const search = () => screen.getByLabelText(t("ui.picker.search"));
const options = () => screen.getAllByRole("option").map((o) => o.textContent);

describe("ModelPicker", () => {
  it("shows_unset_until_a_model_is_chosen_and_then_service_and_model", () => {
    setup();
    expect(button().textContent).toContain(t("ui.picker.unset"));
    cleanup();
    setup({ provider_id: 2, model: "llama" });
    expect(button().textContent).toContain("Local");
    expect(button().textContent).toContain("llama");
  });

  it("opens_a_list_grouped_by_service_with_the_current_one_marked", () => {
    setup({ provider_id: 1, model: "gpt-b" });
    expect(button().getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(button());
    expect(button().getAttribute("aria-expanded")).toBe("true");
    expect(options()).toEqual([
      "gpt-a",
      `gpt-b${t("ui.picker.current")}`,
      "llama",
      "opus",
      t("ui.picker.manual"),
    ]);
    expect(
      screen.getByText(new RegExp(t("ui.picker.subscription"))),
    ).toBeTruthy();
    const on = screen
      .getAllByRole("option")
      .filter((o) => o.getAttribute("aria-selected") === "true");
    expect(on).toHaveLength(1);
  });

  it("clicking_a_model_picks_it_and_closes", () => {
    const { onPick } = setup();
    fireEvent.click(button());
    fireEvent.click(screen.getByRole("option", { name: "llama" }));
    expect(onPick).toHaveBeenCalledWith(2, "llama");
    expect(screen.queryByRole("listbox")).toBeNull();
  });

  it("search_filters_by_model_or_service_name_and_hides_the_manual_row", () => {
    setup();
    fireEvent.click(button());
    fireEvent.change(search(), { target: { value: "GPT-A" } });
    expect(options()).toEqual(["gpt-a"]);
    fireEvent.change(search(), { target: { value: "local" } });
    expect(options()).toEqual(["llama"]);
    fireEvent.change(search(), { target: { value: "zzz" } });
    expect(screen.getByText(t("ui.picker.none"))).toBeTruthy();
    expect(screen.queryAllByRole("option")).toHaveLength(0);
  });

  it("arrow_keys_move_and_enter_picks", () => {
    const { onPick } = setup();
    fireEvent.click(button());
    fireEvent.keyDown(search(), { key: "ArrowDown" });
    fireEvent.keyDown(search(), { key: "ArrowDown" });
    fireEvent.keyDown(search(), { key: "ArrowUp" });
    fireEvent.keyDown(search(), { key: "Enter" });
    expect(onPick).toHaveBeenCalledWith(1, "gpt-b");
  });

  it("arrow_down_stops_at_the_manual_row_and_enter_there_asks_for_typing", () => {
    const { onManual, onPick } = setup();
    fireEvent.click(button());
    for (let i = 0; i < 10; i++)
      fireEvent.keyDown(search(), { key: "ArrowDown" });
    fireEvent.keyDown(search(), { key: "Enter" });
    expect(onManual).toHaveBeenCalledTimes(1);
    expect(onPick).not.toHaveBeenCalled();
  });

  it("the_manual_row_can_be_clicked", () => {
    const { onManual } = setup();
    fireEvent.click(button());
    fireEvent.mouseEnter(screen.getByText(t("ui.picker.manual")));
    fireEvent.click(screen.getByText(t("ui.picker.manual")));
    expect(onManual).toHaveBeenCalledTimes(1);
  });

  it("escape_and_outside_click_close_the_list", () => {
    setup();
    fireEvent.click(button());
    fireEvent.keyDown(search(), { key: "Escape" });
    expect(screen.queryByRole("listbox")).toBeNull();
    fireEvent.click(button());
    expect(screen.getByRole("listbox")).toBeTruthy();
    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole("listbox")).toBeNull();
  });

  it("other_keys_pass_through_and_hover_marks_the_active_row", () => {
    setup();
    fireEvent.click(button());
    const stopped = fireEvent.keyDown(search(), { key: "a" });
    expect(stopped).toBe(true);
    fireEvent.mouseEnter(screen.getByRole("option", { name: "opus" }));
    expect(screen.getByRole("option", { name: "opus" }).className).toContain(
      "act",
    );
  });

  it("the_footer_links_to_the_models_page", () => {
    setup();
    fireEvent.click(button());
    expect(
      screen.getByText(t("ui.picker.foot")).closest("a")?.getAttribute("href"),
    ).toBe("#/manage/models");
  });

  it("keys of an input method stay with the words being typed in the search", () => {
    setup();
    fireEvent.click(button());
    const active = () =>
      screen
        .getAllByRole("option")
        .findIndex((o) => o.getAttribute("aria-selected") === "true");
    const was = active();
    for (const key of ["ArrowDown", "Enter", "Escape"])
      fireEvent.keyDown(search(), { key, isComposing: true });
    expect(options().length).toBeGreaterThan(0);
    expect(active()).toBe(was);
  });
});

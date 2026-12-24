import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { DecideChoices } from "./DecideRow";
import { DesignLists } from "./DesignLists";

vi.stubGlobal(
  "ResizeObserver",
  class {
    observe() {}
    disconnect() {}
    unobserve() {}
  },
);
afterEach(cleanup);

it("a search tells its shortcut only while it is empty", () => {
  render(<DesignLists />);
  expect(screen.getByText("Ctrl K")).toBeTruthy();
  fireEvent.change(
    screen.getByRole("searchbox", { name: t("ui.design.keysLabel") }),
    { target: { value: "x" } },
  );
  expect(screen.queryByText("Ctrl K")).toBeNull();
});

it("a menu with pictures shows that of the picked one on its button", () => {
  render(<DesignLists />);
  const button = screen.getByRole("button", {
    name: t("ui.design.softLabel"),
  });
  fireEvent.click(button);
  fireEvent.click(screen.getByRole("option", { name: t("ui.design.optionB") }));
  expect(button.textContent).toContain(t("ui.design.optionB"));
  expect(button.querySelectorAll("svg")).toHaveLength(2);
});

it("choices answer with their place in the list", () => {
  const onPick = vi.fn();
  render(
    <DecideChoices
      items={[
        { key: "a", text: "A" },
        { key: "b", text: "B" },
      ]}
      onPick={onPick}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "B" }));
  expect(onPick).toHaveBeenCalledWith(1);
});

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { fakeApi } from "../lib/fakeApi.testutil";
import { DesignParts } from "./DesignParts";

beforeEach(() => {
  fakeApi({ "GET /bots": { bots: [] } });
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const open = (key: Parameters<typeof t>[0]) =>
  fireEvent.click(screen.getByRole("button", { name: t(key) }));

describe("#/design parts", () => {
  it("its controls react and its dialog, drawers and skill card open and close", () => {
    render(<DesignParts />);
    fireEvent.change(screen.getByLabelText(t("ui.design.searchLabel")), {
      target: { value: "x" },
    });
    fireEvent.click(
      screen.getByRole("radio", { name: t("ui.design.segSome") }),
    );
    fireEvent.change(screen.getByLabelText(t("ui.design.sliderLabel")), {
      target: { value: "20" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("ui.design.selectLabel") }),
    );
    fireEvent.click(
      screen.getByRole("option", { name: t("ui.design.optionB") }),
    );
    open("ui.design.openDialog");
    expect(screen.getByRole("dialog")).toBeTruthy();
    fireEvent.keyDown(window, { key: "Escape" });
    open("ui.design.openDrawer");
    expect(screen.getByText(t("ui.design.drawerTitle"))).toBeTruthy();
    fireEvent.keyDown(window, { key: "Escape" });
    open("ui.design.openWide");
    fireEvent.keyDown(window, { key: "Escape" });
    open("ui.design.skillCard");
    expect(
      screen.getAllByText(new RegExp(t("ui.design.skillName"))).length,
    ).toBeGreaterThan(0);
  });
});

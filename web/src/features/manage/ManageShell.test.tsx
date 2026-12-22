import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { ManageShell } from "./ManageShell";

const noNew = () => null;

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});
beforeEach(() => {
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
});

const ROUTES = {
  "GET /bots": { bots: [] },
  "GET /providers": { providers: [] },
  "GET /secrets": { secrets: [], locked: null, recovery_acknowledged: true },
  "GET /gate/rules": { rules: [] },
};

describe("ManageShell", () => {
  it("the_rail_links_every_section_and_marks_the_current_one", () => {
    fakeApi(ROUTES);
    render(<ManageShell newBot={noNew} item="models" />);
    const nav = screen.getByRole("navigation", { name: t("manage.nav") });
    const links = Array.from(
      nav.querySelectorAll<HTMLAnchorElement>(".entries a"),
    );
    expect(links.map((a) => a.getAttribute("href"))).toEqual([
      "#/manage/bot",
      "#/manage/models",
      "#/manage/skills",
      "#/manage/machines",
      "#/manage/security",
      "#/manage/system",
    ]);
    expect(
      links.filter((a) => a.className === "on").map((a) => a.textContent),
    ).toEqual([t("manage.models")]);
    expect(nav.querySelector(".back")?.getAttribute("href")).toBe("#/");
  });

  it("each_item_shows_its_page_under_its_heading", async () => {
    fakeApi(ROUTES);
    const { rerender } = render(<ManageShell newBot={noNew} item="security" />);
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(
      t("manage.security"),
    );
    expect(await screen.findByText(t("security.recovery.title"))).toBeTruthy();
    rerender(<ManageShell newBot={noNew} item="models" />);
    expect(await screen.findByText(t("models.empty"))).toBeTruthy();
    rerender(<ManageShell newBot={noNew} item="bot" />);
    expect(await screen.findByText(t("bots.defaultAll"))).toBeTruthy();
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Bot");
  });

  it("machines_has_its_page_and_unknown_items_fall_back_to_bots", async () => {
    fakeApi({
      ...ROUTES,
      "GET /machines": { machines: [], host_version: "0.1.0" },
      "GET /devices": { devices: [] },
    });
    const { rerender } = render(<ManageShell newBot={noNew} item="machines" />);
    expect(await screen.findByText(t("machines.empty"))).toBeTruthy();
    rerender(<ManageShell newBot={noNew} item="nonsense" />);
    expect(await screen.findByText(t("bots.defaultAll"))).toBeTruthy();
  });

  // FR-set-26: a new version puts a yellow dot by 系統
  it("a_new_version_puts_a_dot_by_the_system_entry", async () => {
    fakeApi({
      ...ROUTES,
      "GET /system/update": {
        current: "0.1.0",
        source_set: true,
        auto_check: true,
        checked: { at_ms: 1, latest: "0.2.0", auto: true },
        available: true,
        last: null,
      },
    });
    render(<ManageShell newBot={noNew} item="models" />);
    const dot = await screen.findByRole("img", { name: t("update.dot") });
    expect(dot.closest("a")?.getAttribute("href")).toBe("#/manage/system");
  });
});

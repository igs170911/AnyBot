import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../i18n";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { ManageShell } from "./ManageShell";

afterEach(cleanup);

const ROUTES = {
  "GET /bots": { bots: [] },
  "GET /providers": { providers: [] },
  "GET /secrets": { secrets: [], locked: null, recovery_acknowledged: true },
  "GET /gate/rules": { rules: [] },
};

describe("ManageShell", () => {
  it("the_rail_links_every_section_and_marks_the_current_one", () => {
    fakeApi(ROUTES);
    render(<ManageShell item="models" />);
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
    const { rerender } = render(<ManageShell item="security" />);
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(
      t("manage.security"),
    );
    expect(await screen.findByText(t("security.recovery.title"))).toBeTruthy();
    rerender(<ManageShell item="models" />);
    expect(await screen.findByText(t("models.empty"))).toBeTruthy();
    rerender(<ManageShell item="bot" />);
    expect(await screen.findByText(t("bots.defaultAll"))).toBeTruthy();
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Bot");
  });

  it("sections_without_a_page_yet_say_empty_and_unknown_items_fall_back_to_bots", async () => {
    fakeApi(ROUTES);
    const { rerender } = render(<ManageShell item="skills" />);
    expect(screen.getByText(t("manage.empty"))).toBeTruthy();
    rerender(<ManageShell item="nonsense" />);
    expect(await screen.findByText(t("bots.defaultAll"))).toBeTruthy();
  });

  it("the_search_box_keeps_what_is_typed", () => {
    fakeApi(ROUTES);
    render(<ManageShell item="skills" />);
    const box = screen.getByLabelText(t("manage.search")) as HTMLInputElement;
    fireEvent.change(box, { target: { value: "abc" } });
    expect(box.value).toBe("abc");
  });
});

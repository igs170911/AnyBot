import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { onOpenPalette } from "../../lib/paletteStore";
import { setWidth } from "../../ui/sideWidth";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

import { Rail } from "./Rail";

let desktop = true;
beforeEach(() => {
  window.location.hash = "#/";
  localStorage.clear();
  desktop = true;
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
  vi.stubGlobal("matchMedia", () => ({
    matches: desktop,
    addEventListener() {},
    removeEventListener() {},
  }));
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function setup() {
  fakeApi({});
  const many = Array.from({ length: 12 }, (_, i) =>
    bot(i + 2, { name: `Bot${i + 2}`, group_id: i % 2 ? 1 : null }),
  );
  render(
    <Rail
      view=""
      bots={[bot(1, { name: "Alpha", pinned: true }), ...many]}
      answering={{}}
      groups={[{ id: 1, name: "Work", sort: 1 }]}
      changed={vi.fn()}
      open={false}
      close={vi.fn()}
      onLoggedOut={vi.fn()}
    />,
  );
  return document.querySelector("nav.rail") as HTMLElement;
}

describe("the Bot list's width", () => {
  it("has_a_splitter_on_a_computer_and_none_on_a_phone", () => {
    setup();
    const split = screen.getByRole("separator", {
      name: t("ui.splitter.rail"),
    });
    expect(split.getAttribute("aria-valuemin")).toBe("64");
    expect(split.getAttribute("aria-valuemax")).toBe("360");
    cleanup();
    desktop = false;
    setup();
    expect(screen.queryByRole("separator")).toBeNull();
  });

  it("under_140px_shows_only_faces_with_names_as_tooltips", () => {
    const nav = setup();
    expect(nav.classList.contains("compact")).toBe(false);
    expect(screen.getByRole("searchbox")).toBeTruthy();
    act(() => setWidth("rail", 139));
    expect(nav.classList.contains("compact")).toBe(true);
    // every Bot is still a link, its name the tooltip
    const alpha = screen.getByRole("link", { name: "Alpha" });
    expect(alpha.getAttribute("title")).toBe("Alpha");
    expect(
      screen.getByRole("link", { name: "Bot3" }).getAttribute("title"),
    ).toBe("Bot3");
    // the views and 管理 keep a name and a tooltip
    const manage = screen.getByRole("button", { name: t("shell.manage") });
    expect(manage.getAttribute("title")).toBe(t("shell.manage"));
    const memory = screen.getByRole("link", { name: t("shell.views.memory") });
    expect(memory.getAttribute("title")).toBe(t("shell.views.memory"));
    // the section head says its name on hover; its menu is still there
    expect(screen.getByRole("button", { name: "Work" })).toBeTruthy();
    expect(
      screen.getByRole("button", {
        name: t("shell.group.options", { name: "Work" }),
      }),
    ).toBeTruthy();
    // a Bot's menu is still reachable
    fireEvent.click(
      screen.getByRole("button", {
        name: t("shell.menu.options", { name: "Alpha" }),
      }),
    );
    expect(screen.getByRole("menu")).toBeTruthy();
    // the search box has no room: a button opens the same search in the middle
    expect(screen.queryByRole("searchbox")).toBeNull();
    const opened = vi.fn();
    const off = onOpenPalette(opened);
    fireEvent.click(
      screen.getByRole("button", { name: t("shell.find.label") }),
    );
    expect(opened).toHaveBeenCalledOnce();
    off();
  });

  it("at_140px_and_on_a_phone_keeps_the_names", () => {
    const nav = setup();
    act(() => setWidth("rail", 140));
    expect(nav.classList.contains("compact")).toBe(false);
    cleanup();
    desktop = false;
    localStorage.setItem("anybot.width.rail", "64");
    expect(setup().classList.contains("compact")).toBe(false);
  });
});

import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { Drawer } from "./Drawer";
import { setWidth, widthOf } from "./sideWidth";

let desktop = true;
beforeEach(() => {
  localStorage.clear();
  desktop = true;
  Object.defineProperty(window, "innerWidth", {
    value: 1440,
    configurable: true,
  });
  vi.stubGlobal("matchMedia", () => ({
    matches: desktop,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const split = () =>
  screen.queryByRole("separator", { name: t("ui.splitter.drawer") });

describe("a drawer's width", () => {
  it("drags_from_its_left_edge_and_is_kept", () => {
    render(
      <Drawer title="d" onClose={() => {}}>
        x
      </Drawer>,
    );
    const el = split();
    expect(el?.getAttribute("aria-valuenow")).toBe("440");
    expect(el?.getAttribute("aria-valuemin")).toBe("320");
    // 1440 - 236 (the Bot list) - 420 (the chat)
    expect(el?.getAttribute("aria-valuemax")).toBe("784");
    if (!el) return;
    fireEvent.pointerDown(el, { button: 0, clientX: 1000, pointerId: 1 });
    fireEvent.pointerMove(el, { clientX: 900, pointerId: 1 });
    fireEvent.pointerUp(el, { pointerId: 1 });
    expect(widthOf("drawer")).toBe(540);
    expect(localStorage.getItem("anybot.width.drawer")).toBe("540");
    fireEvent.doubleClick(el);
    expect(widthOf("drawer")).toBe(440);
  });

  it("a_wide_drawer_keeps_its_own_width_and_has_no_splitter_while_covering_the_window", () => {
    act(() => setWidth("drawer", 600));
    render(
      <Drawer title="d" size="wide" onClose={() => {}}>
        x
      </Drawer>,
    );
    expect(split()?.getAttribute("aria-valuenow")).toBe("864");
    fireEvent.click(
      screen.getByRole("button", { name: t("ui.drawer.bigger") }),
    );
    expect(split()).toBeNull();
  });

  it("has_no_splitter_on_a_phone", () => {
    desktop = false;
    render(
      <Drawer title="d" onClose={() => {}}>
        x
      </Drawer>,
    );
    expect(split()).toBeNull();
  });
});

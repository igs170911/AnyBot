import fc from "fast-check";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  applyWidths,
  CHAT_MIN,
  DRAWER_MIN,
  defaultOf,
  RAIL,
  rangeOf,
  resetWidth,
  setWidth,
  widthOf,
} from "./sideWidth";

const at = (w: number) => {
  Object.defineProperty(window, "innerWidth", { value: w, configurable: true });
};

beforeEach(() => {
  localStorage.clear();
  at(1440);
});
afterEach(() => {
  vi.restoreAllMocks();
  applyWidths(false);
});

describe("side widths", () => {
  // the chat's own buttons were under the drawer in a window of 1101 to 1600px
  it("a_wide_drawer_leaves_the_chat_its_width_in_every_window_it_stands_beside_it", () => {
    for (const w of [1101, 1280, 1440, 1600, 1920, 2560]) {
      at(w);
      expect(
        w - widthOf("rail") - widthOf("wide"),
        `${w}`,
      ).toBeGreaterThanOrEqual(CHAT_MIN);
    }
  });

  it("are_the_defaults_until_set", () => {
    expect(widthOf("rail")).toBe(236);
    expect(widthOf("drawer")).toBe(440);
    expect(widthOf("wide")).toBe(784);
    at(2400);
    expect(widthOf("wide")).toBe(1100);
  });

  it("keep_a_set_width_in_local_storage_and_read_it_back", () => {
    setWidth("rail", 180);
    expect(localStorage.getItem("anybot.width.rail")).toBe("180");
    expect(widthOf("rail")).toBe(180);
    resetWidth("rail");
    expect(localStorage.getItem("anybot.width.rail")).toBeNull();
    expect(widthOf("rail")).toBe(RAIL.def);
  });

  it("clamp_the_rail_to_64_360", () => {
    setWidth("rail", 10);
    expect(widthOf("rail")).toBe(64);
    setWidth("rail", 9999);
    expect(widthOf("rail")).toBe(360);
  });

  it("leave_the_chat_420px_beside_a_drawer", () => {
    setWidth("rail", 300);
    setWidth("drawer", 5000);
    expect(widthOf("drawer")).toBe(1440 - 300 - CHAT_MIN);
    setWidth("drawer", 10);
    expect(widthOf("drawer")).toBe(DRAWER_MIN);
  });

  it("follow_the_window_a_kept_drawer_width_that_no_longer_fits_shrinks", () => {
    setWidth("drawer", 700);
    expect(widthOf("drawer")).toBe(700);
    at(1000);
    expect(widthOf("drawer")).toBe(440);
  });

  it("read_garbage_or_a_throwing_storage_as_the_default", () => {
    localStorage.setItem("anybot.width.rail", "wide");
    expect(widthOf("rail")).toBe(236);
    localStorage.setItem("anybot.width.rail", "-5");
    expect(widthOf("rail")).toBe(236);
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    expect(widthOf("drawer")).toBe(440);
  });

  it("hold_a_drag_for_the_page_when_storage_refuses_writes", () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("quota");
    });
    setWidth("rail", 120);
    expect(widthOf("rail")).toBe(120);
    resetWidth("rail");
    expect(widthOf("rail")).toBe(236);
  });

  it("set_css_variables_only_for_kept_sides_and_only_where_resizable", () => {
    const style = document.documentElement.style;
    setWidth("rail", 100);
    applyWidths(true);
    expect(style.getPropertyValue("--rail-w")).toBe("100px");
    expect(style.getPropertyValue("--drawer-w")).toBe("");
    applyWidths(false);
    expect(style.getPropertyValue("--rail-w")).toBe("");
  });

  // any stored text and any window: the width is inside its range, and a drawer leaves the chat 420px unless its default does not
  it("always_land_inside_the_range_whatever_is_stored", () => {
    fc.assert(
      fc.property(
        fc.string(),
        fc.string(),
        fc.integer({ min: 721, max: 4000 }),
        (rail, drawer, vw) => {
          localStorage.setItem("anybot.width.rail", rail);
          localStorage.setItem("anybot.width.drawer", drawer);
          at(vw);
          const r = widthOf("rail");
          const d = widthOf("drawer");
          expect(r).toBeGreaterThanOrEqual(RAIL.min);
          expect(r).toBeLessThanOrEqual(RAIL.max);
          const { min, max } = rangeOf("drawer");
          expect(d).toBeGreaterThanOrEqual(min);
          expect(d).toBeLessThanOrEqual(max);
          if (d > defaultOf("drawer") && d > DRAWER_MIN)
            expect(vw - r - d).toBeGreaterThanOrEqual(CHAT_MIN);
        },
      ),
    );
  });
});

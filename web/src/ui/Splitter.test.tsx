import {
  act,
  cleanup,
  fireEvent,
  render,
  renderHook,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { Splitter, useSideSplit } from "./Splitter";
import { widthOf } from "./sideWidth";

let desktop = true;
beforeEach(() => {
  localStorage.clear();
  desktop = true;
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

function sample(edge: "start" | "end" = "end") {
  const onChange = vi.fn();
  const onReset = vi.fn();
  render(
    <Splitter
      value={200}
      min={64}
      max={360}
      edge={edge}
      label="split"
      onChange={onChange}
      onReset={onReset}
    />,
  );
  return {
    el: screen.getByRole("separator", { name: "split" }),
    onChange,
    onReset,
  };
}

describe("Splitter", () => {
  it("is_a_focusable_vertical_separator_with_its_value_and_range", () => {
    const { el } = sample();
    expect(el.getAttribute("aria-orientation")).toBe("vertical");
    expect(el.getAttribute("aria-valuenow")).toBe("200");
    expect(el.getAttribute("aria-valuemin")).toBe("64");
    expect(el.getAttribute("aria-valuemax")).toBe("360");
    expect(el.tabIndex).toBe(0);
  });

  it("drags_wider_and_narrower_within_the_range", () => {
    const { el, onChange } = sample();
    fireEvent.pointerDown(el, { button: 0, clientX: 200, pointerId: 1 });
    expect(document.documentElement.dataset.resizing).toBe("true");
    fireEvent.pointerMove(el, { clientX: 250, pointerId: 1 });
    expect(onChange).toHaveBeenLastCalledWith(250);
    fireEvent.pointerMove(el, { clientX: -500, pointerId: 1 });
    expect(onChange).toHaveBeenLastCalledWith(64);
    fireEvent.pointerMove(el, { clientX: 2000, pointerId: 1 });
    expect(onChange).toHaveBeenLastCalledWith(360);
    fireEvent.pointerUp(el, { pointerId: 1 });
    expect(document.documentElement.dataset.resizing).toBeUndefined();
    onChange.mockClear();
    fireEvent.pointerMove(el, { clientX: 100, pointerId: 1 });
    expect(onChange).not.toHaveBeenCalled();
  });

  it("a_panel_at_the_right_grows_when_dragged_left", () => {
    const { el, onChange } = sample("start");
    fireEvent.pointerDown(el, { button: 0, clientX: 1000, pointerId: 1 });
    fireEvent.pointerMove(el, { clientX: 960, pointerId: 1 });
    expect(onChange).toHaveBeenLastCalledWith(240);
  });

  it("moves_16px_per_arrow_key_and_to_the_ends_with_home_and_end", () => {
    const { el, onChange } = sample();
    fireEvent.keyDown(el, { key: "ArrowRight" });
    expect(onChange).toHaveBeenLastCalledWith(216);
    fireEvent.keyDown(el, { key: "ArrowLeft" });
    expect(onChange).toHaveBeenLastCalledWith(184);
    fireEvent.keyDown(el, { key: "Home" });
    expect(onChange).toHaveBeenLastCalledWith(64);
    fireEvent.keyDown(el, { key: "End" });
    expect(onChange).toHaveBeenLastCalledWith(360);
  });

  it("the_arrows_follow_the_line_for_a_panel_at_the_right", () => {
    const { el, onChange } = sample("start");
    fireEvent.keyDown(el, { key: "ArrowLeft" });
    expect(onChange).toHaveBeenLastCalledWith(216);
  });

  it("a_double_click_resets", () => {
    const { el, onReset } = sample();
    fireEvent.doubleClick(el);
    expect(onReset).toHaveBeenCalledTimes(1);
  });
});

describe("useSideSplit", () => {
  it("is_null_where_nothing_resizes", () => {
    desktop = false;
    const { result } = renderHook(() => useSideSplit("rail"));
    expect(result.current).toBeNull();
  });

  it("stores_the_width_and_resets_it", () => {
    const { result } = renderHook(() => useSideSplit("rail"));
    expect(result.current?.label).toBe(t("ui.splitter.rail"));
    expect(result.current?.value).toBe(236);
    act(() => result.current?.onChange(120));
    expect(result.current?.value).toBe(120);
    expect(localStorage.getItem("anybot.width.rail")).toBe("120");
    act(() => result.current?.onReset());
    expect(widthOf("rail")).toBe(236);
    expect(result.current?.value).toBe(236);
  });

  it("a_drawer_splitter_sits_at_its_left_edge", () => {
    const { result } = renderHook(() => useSideSplit("drawer"));
    expect(result.current?.edge).toBe("start");
    expect(result.current?.min).toBe(320);
  });
});

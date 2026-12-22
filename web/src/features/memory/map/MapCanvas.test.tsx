import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fakeCanvas, windowOf } from "./canvas.testutil";
import { MapCanvas, nextPoint } from "./MapCanvas";
import { DATA } from "./map.testutil";
import { chart, FIRST_KINDS, sceneOf } from "./scene";
import type { View } from "./view";

let texts: string[];
beforeEach(() => {
  texts = fakeCanvas().texts;
  windowOf(1000, 600);
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const sceneFor = (open: number | null, lit: number[] = []) =>
  sceneOf(chart(DATA, 1.7), {
    kinds: FIRST_KINDS,
    until: 1e9,
    alike: false,
    floor: 60,
    lit: new Set(lit),
    open,
    restName: (k) => `rest ${k}`,
  });

function mount(
  more: Partial<Parameters<typeof MapCanvas>[0]> & { open?: number } = {},
) {
  const { open = null, ...rest } = more;
  const onSelect = vi.fn();
  const onLeave = vi.fn();
  const scene = sceneFor(open);
  const props = {
    scene,
    label: "map",
    onSelect,
    onLeave,
    refit: "a",
    cover: null,
    ...rest,
  };
  const r = render(<MapCanvas {...props} />);
  const c = screen.getByLabelText("map") as HTMLCanvasElement;
  c.getBoundingClientRect = () => ({ left: 0, top: 0 }) as DOMRect;
  /** The view as it would be kept on leaving. */
  const view = (): View => {
    onLeave.mockClear();
    fireEvent(window, new Event("pagehide"));
    return onLeave.mock.calls[0]?.[0] as View;
  };
  const at = (i: number) => {
    const v = view();
    return {
      clientX: (scene.xy[i * 2] ?? 0) * v.k + v.tx,
      clientY: (scene.xy[i * 2 + 1] ?? 0) * v.k + v.ty,
    };
  };
  const press = (p: { clientX: number; clientY: number }) => {
    fireEvent.pointerDown(c, { pointerId: 1, ...p });
    fireEvent.pointerUp(c, { pointerId: 1, ...p });
  };
  return { ...r, props, c, onSelect, onLeave, view, at, press };
}

describe("MapCanvas", () => {
  // FR-mem-38
  it("a_press_opens_the_note_and_a_drag_only_moves_the_map", () => {
    const m = mount();
    m.press(m.at(3));
    expect(m.onSelect).toHaveBeenCalledWith(3);
    m.onSelect.mockClear();
    const from = m.at(3);
    const before = m.view();
    fireEvent.pointerDown(m.c, { pointerId: 1, ...from });
    fireEvent.pointerMove(m.c, {
      pointerId: 1,
      clientX: from.clientX + 60,
      clientY: from.clientY + 30,
    });
    fireEvent.pointerUp(m.c, { pointerId: 1, ...m.at(3) });
    expect(m.onSelect).not.toHaveBeenCalled();
    expect(m.view().tx).toBeCloseTo(before.tx + 60);
    expect(m.view().ty).toBeCloseTo(before.ty + 30);
  });

  it("a_press_on_a_group_looks_closer_and_on_nothing_lets_the_note_go", () => {
    windowOf(500, 300);
    const m = mount();
    const before = m.view();
    const g = m.props.scene.spots[0];
    if (!g) throw new Error("no group");
    m.press({
      clientX: g.x * before.k + before.tx,
      clientY: (g.y + g.r) * before.k + before.ty - 3,
    });
    expect(m.onSelect).not.toHaveBeenCalled();
    expect(m.view().k).toBeGreaterThan(before.k);
    cleanup();
    const n = mount({ open: 1 });
    n.press({ clientX: 2, clientY: 298 });
    expect(n.onSelect).toHaveBeenCalledWith(-1);
  });

  // a light swipe used to be twenty steps of 1.15: sixteen times closer
  it("the_wheel_zooms_by_how_far_it_turned", () => {
    const m = mount();
    const before = m.view().k;
    for (let i = 0; i < 20; i++)
      fireEvent.wheel(m.c, { deltaY: -4, clientX: 10, clientY: 10 });
    const light = m.view().k / before;
    expect(light).toBeGreaterThan(1.05);
    expect(light).toBeLessThan(1.4);
    fireEvent.wheel(m.c, { deltaY: 100, clientX: 10, clientY: 10 });
    expect(m.view().k).toBeLessThan(before);
    // a trackpad pinch: small steps, stronger
    const k = m.view().k;
    fireEvent.wheel(m.c, { deltaY: -10, ctrlKey: true });
    expect(m.view().k / k).toBeCloseTo(Math.exp(0.1));
  });

  it("two_fingers_pinch_and_it_is_not_a_press", () => {
    const m = mount();
    const before = m.view();
    const p = (id: number, x: number) => ({
      pointerId: id,
      pointerType: "touch",
      clientX: x,
      clientY: 300,
    });
    fireEvent.pointerDown(m.c, p(1, 400));
    fireEvent.pointerDown(m.c, p(2, 500));
    fireEvent.pointerMove(m.c, p(2, 600));
    fireEvent.pointerUp(m.c, p(2, 600));
    fireEvent.pointerUp(m.c, p(1, 400));
    const after = m.view();
    expect(after.k).toBeCloseTo(before.k * 2);
    // the place between the fingers stays between them
    expect((500 - after.tx) / after.k).toBeCloseTo(
      (450 - before.tx) / before.k,
    );
    expect(m.onSelect).not.toHaveBeenCalled();
    fireEvent.pointerDown(m.c, p(1, 400));
    fireEvent.pointerCancel(m.c, p(1, 400));
    expect(m.onSelect).not.toHaveBeenCalled();
  });

  it("buttons_and_keys_zoom_and_show_everything", () => {
    const m = mount();
    const whole = m.view().k;
    fireEvent.click(screen.getByRole("button", { name: "放大" }));
    expect(m.view().k).toBeGreaterThan(whole);
    fireEvent.click(screen.getByRole("button", { name: "縮小" }));
    expect(m.view().k).toBeCloseTo(whole);
    fireEvent.keyDown(m.c, { key: "+" });
    expect(m.view().k).toBeCloseTo(whole * 1.25);
    fireEvent.keyDown(m.c, { key: "-" });
    fireEvent.keyDown(m.c, { key: "ArrowRight" });
    expect(m.view().tx).not.toBeCloseTo(0);
    fireEvent.keyDown(m.c, { key: "0" });
    expect(m.view().k).toBeCloseTo(whole);
    fireEvent.click(screen.getByRole("button", { name: "放大" }));
    fireEvent.click(screen.getByRole("button", { name: "符合畫面" }));
    expect(m.view().k).toBeCloseTo(whole);
  });

  it("the_keyboard_goes_from_note_to_note", () => {
    const m = mount();
    // an Enter that confirms an input method's word is not one for the map
    fireEvent.keyDown(m.c, { key: "Enter", keyCode: 229 });
    expect(m.onSelect).not.toHaveBeenCalled();
    fireEvent.keyDown(m.c, { key: "Enter" });
    expect(m.onSelect).toHaveBeenCalledTimes(1);
    expect(m.onSelect.mock.calls[0]?.[0]).toBeGreaterThanOrEqual(0);
    cleanup();
    const n = mount({ open: 1 });
    fireEvent.keyDown(n.c, { key: "ArrowUp" });
    const up = nextPoint(n.props.scene, 0, [0, -1]);
    expect(n.onSelect).toHaveBeenCalledWith(up);
    expect(n.props.scene.xy[up * 2 + 1]).toBeLessThan(n.props.scene.xy[1] ?? 0);
    fireEvent.keyDown(n.c, { key: "Escape" });
    expect(n.onSelect).toHaveBeenLastCalledWith(-1);
    fireEvent.keyDown(n.c, { key: "x" });
    expect(n.onSelect).toHaveBeenCalledTimes(2);
  });

  it("a_note_opened_from_elsewhere_comes_out_from_under_the_panel", () => {
    const start = { k: 1, tx: -5000, ty: -5000 };
    const m = mount({ start });
    expect(m.view()).toEqual(start);
    m.rerender(
      <MapCanvas
        {...m.props}
        scene={sceneFor(1)}
        cover="right"
        start={start}
      />,
    );
    const p = m.at(0);
    expect(p.clientX).toBeCloseTo((1000 - 340) / 2);
    expect(p.clientY).toBeCloseTo(300);
  });

  it("comes_back_to_the_same_view_with_the_note_still_open", () => {
    const start = { k: 1.3, tx: 400, ty: 300 };
    expect(mount({ open: 1, start }).view()).toEqual(start);
  });

  it("looks_at_the_lit_notes_when_they_change_and_keeps_the_view_on_leaving", () => {
    windowOf(500, 300);
    const m = mount();
    const whole = m.view().k;
    m.rerender(
      <MapCanvas {...m.props} scene={sceneFor(null, [6])} refit="b" />,
    );
    expect(m.view().k).toBeGreaterThan(whole);
    m.onLeave.mockClear();
    m.unmount();
    expect(m.onLeave).toHaveBeenCalledTimes(1);
  });

  it("the_note_under_the_mouse_is_named", () => {
    const m = mount({ start: { k: 0.2, tx: 500, ty: 300 } });
    expect(texts).not.toContain("Lights");
    fireEvent.pointerMove(m.c, { pointerId: 1, ...m.at(2) });
    expect(texts).toContain("Lights");
    fireEvent.pointerLeave(m.c);
    texts.length = 0;
    fireEvent.pointerMove(m.c, {
      pointerId: 1,
      pointerType: "touch",
      ...m.at(2),
    });
    expect(texts).not.toContain("Lights");
  });
});

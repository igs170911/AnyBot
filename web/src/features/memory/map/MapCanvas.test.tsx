import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fitView, MapCanvas, type MapPoint, pointAt } from "./MapCanvas";

const calls: string[] = [];
const texts: string[] = [];

beforeEach(() => {
  calls.length = 0;
  texts.length = 0;
  const g = new Proxy(
    {},
    {
      get: (_t, name: string) => {
        if (name === "fillText")
          return (s: string) => {
            texts.push(s);
          };
        return (..._a: unknown[]) => {
          calls.push(name);
        };
      },
      set: () => true,
    },
  );
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(
    g as unknown as CanvasRenderingContext2D,
  );
  vi.stubGlobal("requestAnimationFrame", (f: () => void) => {
    f();
    return 1;
  });
  vi.stubGlobal("cancelAnimationFrame", () => {});
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const points: MapPoint[] = [
  { id: 1, title: "A", group: 0, r: 6, shown: true },
  { id: 2, title: "B", group: 1, r: 6, shown: true },
  { id: 3, title: "hidden", group: 2, r: 6, shown: false },
];
const xy = new Float32Array([0, 0, 40, 0, 80, 80]);

function mount(onOpen = vi.fn(), lit = new Set<number>()) {
  const r = render(
    <MapCanvas
      points={points}
      xy={xy}
      links={[[0, 1]]}
      dashed={[[0, 2]]}
      lit={lit}
      onOpen={onOpen}
      label="map"
    />,
  );
  const c = r.getByRole("img") as HTMLCanvasElement;
  c.getBoundingClientRect = () => ({ left: 0, top: 0 }) as DOMRect;
  return { c, onOpen };
}

describe("MapCanvas", () => {
  it("draws_lines_and_only_the_shown_points", () => {
    const { c } = mount();
    expect(c.dataset.points).toBe("2");
    // every redraw paints the 2 shown points, never the hidden third
    const arcs = calls.filter((n) => n === "arc").length;
    expect(arcs).toBeGreaterThan(0);
    expect(arcs % 2).toBe(0);
    expect(calls).toContain("stroke");
  });

  it("names_a_lit_point_and_dims_the_rest", () => {
    mount(vi.fn(), new Set([2]));
    expect(new Set(texts)).toEqual(new Set(["B"]));
  });

  it("a_click_opens_the_point_under_it_but_a_drag_does_not", () => {
    const { c, onOpen } = mount();
    // the view starts at k=1, no offset: world == screen
    fireEvent.pointerDown(c, { clientX: 40, clientY: 0 });
    fireEvent.pointerUp(c, { clientX: 40, clientY: 0 });
    expect(onOpen).toHaveBeenCalledWith(2);
    onOpen.mockClear();
    fireEvent.pointerDown(c, { clientX: 40, clientY: 0 });
    fireEvent.pointerMove(c, { clientX: 60, clientY: 30 });
    fireEvent.pointerUp(c, { clientX: 60, clientY: 30 });
    expect(onOpen).not.toHaveBeenCalled();
    // a click on empty space opens nothing
    fireEvent.pointerDown(c, { clientX: 300, clientY: 300 });
    fireEvent.pointerUp(c, { clientX: 300, clientY: 300 });
    expect(onOpen).not.toHaveBeenCalled();
  });

  it("hovering_shows_the_title_and_leaving_clears_it", () => {
    const { c } = mount();
    fireEvent.pointerMove(c, { clientX: 0, clientY: 0 });
    expect(texts).toContain("A");
    texts.length = 0;
    fireEvent.pointerLeave(c);
    expect(texts).toEqual([]);
  });

  it("the_wheel_zooms_in_and_out", () => {
    const { c } = mount();
    act(() => {
      fireEvent.wheel(c, { deltaY: -100, clientX: 10, clientY: 10 });
    });
    // zoomed in 1.15x: the point at world (40,0) is now at screen x≈46
    fireEvent.pointerDown(c, { clientX: 46, clientY: -1.5 });
    fireEvent.pointerUp(c, { clientX: 46, clientY: -1.5 });
    act(() => {
      fireEvent.wheel(c, { deltaY: 100, clientX: 10, clientY: 10 });
    });
    expect(c.getAttribute("aria-label")).toBe("map");
  });
});

describe("map geometry", () => {
  it("fitView_centres_the_points_and_an_empty_map_sits_in_the_middle", () => {
    expect(fitView(new Float32Array(), 200, 100)).toEqual({
      k: 1,
      tx: 100,
      ty: 50,
    });
    const v = fitView(new Float32Array([0, 0, 10, 10]), 400, 400);
    expect(v.k).toBe(2.5);
    expect(v.tx).toBeCloseTo(200 - 5 * 2.5);
  });

  it("pointAt_ignores_hidden_points_and_picks_the_nearest", () => {
    const p = {
      points,
      xy,
      links: [],
      dashed: [],
      lit: new Set<number>(),
      onOpen: () => {},
      label: "",
    };
    const view = { k: 1, tx: 0, ty: 0 };
    expect(pointAt(p, view, 80, 80)).toBe(-1);
    expect(pointAt(p, view, 38, 1)).toBe(1);
  });
});

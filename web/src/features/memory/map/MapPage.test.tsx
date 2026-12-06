import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../../../lib/api";
import { type MapData, memoryApi } from "../../../lib/memoryApi";
import "../../../ui/select.testutil";
import { fitView, pointAt } from "./MapCanvas";
import { MapPage } from "./MapPage";

beforeEach(() => {
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const data: MapData = {
  nodes: [
    {
      id: 7,
      title: "王小明",
      kind: "person",
      scope: "all",
      owner_bot: null,
      chunks: 2,
      uses: 3,
      created_ms: 100,
      updated_ms: 100,
    },
    {
      id: 8,
      title: "官網",
      kind: "project",
      scope: "all",
      owner_bot: null,
      chunks: 1,
      uses: 0,
      created_ms: 200,
      updated_ms: 200,
    },
  ],
  links: [[8, 7]],
  similar: [[7, 8, 0.7]],
  meaning: { state: "ready" },
};

describe("MapPage", () => {
  // FR-mem-35, FR-mem-30, FR-mem-38
  it("draws_the_notes_and_lights_up_what_a_reply_used_and_a_search", async () => {
    vi.spyOn(api, "bots").mockResolvedValue([]);
    const map = vi.spyOn(memoryApi, "map").mockResolvedValue(data);
    const search = vi.spyOn(memoryApi, "search").mockResolvedValue({
      stats: {} as never,
      notes: [{ id: 8 } as never],
    });
    const { container } = render(<MapPage lit={[7]} />);
    await waitFor(() => expect(container.querySelector("canvas")).toBeTruthy());
    const canvas = container.querySelector("canvas");
    expect(map).toHaveBeenCalledWith(undefined);
    expect(canvas?.getAttribute("data-points")).toBe("2");
    expect(canvas?.getAttribute("data-lit")).toBe("1");
    fireEvent.change(screen.getByLabelText("在地圖上找"), {
      target: { value: "官網" },
    });
    await waitFor(() => expect(canvas?.getAttribute("data-lit")).toBe("2"));
    expect(search).toHaveBeenCalledWith("官網", undefined);
    expect(screen.getByText("亮起 2 篇")).toBeTruthy();
    expect(screen.getByText(/橘＝人/)).toBeTruthy();
  });

  it("says_when_there_are_no_notes_or_it_failed", async () => {
    vi.spyOn(api, "bots").mockResolvedValue([]);
    vi.spyOn(memoryApi, "map").mockResolvedValueOnce({
      ...data,
      nodes: [],
      links: [],
      similar: [],
    });
    render(<MapPage lit={[]} />);
    expect(await screen.findByText("還沒有筆記")).toBeTruthy();
    cleanup();
    vi.spyOn(memoryApi, "map").mockRejectedValue(new Error("x"));
    render(<MapPage lit={[]} />);
    expect(await screen.findByText("地圖讀不到")).toBeTruthy();
  });

  // FR-mem-38: a click opens the note under it
  it("finds_the_point_under_the_pointer", () => {
    const props = {
      points: [
        { id: 7, title: "a", group: 0, r: 5, shown: true },
        { id: 8, title: "b", group: 1, r: 5, shown: false },
      ],
      xy: new Float32Array([0, 0, 50, 50]),
      links: [],
      dashed: [],
      lit: new Set<number>(),
      onOpen: () => {},
      label: "",
    };
    const view = { k: 2, tx: 100, ty: 100 };
    expect(pointAt(props, view, 102, 101)).toBe(0);
    expect(pointAt(props, view, 200, 200)).toBe(-1);
    const fit = fitView(new Float32Array([-10, -10, 10, 10]), 400, 300);
    expect(fit.k).toBe(2.5);
    expect([fit.tx, fit.ty]).toEqual([200, 150]);
    expect(fitView(new Float32Array([]), 400, 300)).toEqual({
      k: 1,
      tx: 200,
      ty: 150,
    });
  });
});

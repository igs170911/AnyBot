import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { api } from "../../lib/api";
import { memoryApi } from "../../lib/memoryApi";
import { MemoryRoute } from "./MemoryRoute";
import { fakeCanvas, windowOf } from "./map/canvas.testutil";
import { DATA } from "./map/map.testutil";

beforeEach(() => {
  fakeCanvas();
  windowOf(1000, 600);
  vi.spyOn(api, "bots").mockResolvedValue([]);
  vi.spyOn(memoryApi, "map").mockResolvedValue(DATA);
  vi.spyOn(memoryApi, "list").mockReturnValue(new Promise(() => {}));
});
afterEach(() => {
  cleanup();
  location.hash = "";
  localStorage.clear();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

// FR-mem-30: the map already open, then 「在地圖上看」 of a reply
it("the_open_map_lights_up_what_another_address_asks_for", async () => {
  location.hash = "#/memory/map";
  render(<MemoryRoute />);
  const map = async () => (await screen.findByLabelText(/^記憶地圖：/)).dataset;
  expect((await map()).lit).toBe("0");
  act(() => {
    location.hash = "#/memory/map/3,4";
    window.dispatchEvent(new HashChangeEvent("hashchange"));
  });
  expect(await screen.findByText("亮起 2 篇")).toBeTruthy();
  expect((await map()).lit).toBe("2");
});

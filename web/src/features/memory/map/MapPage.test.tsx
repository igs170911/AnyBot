import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type Bot } from "../../../lib/api";
import { memoryApi, type NoteDetail } from "../../../lib/memoryApi";
import { pick } from "../../../ui/select.testutil";
import { fakeCanvas, windowOf } from "./canvas.testutil";
import { MapPage } from "./MapPage";
import { DATA } from "./map.testutil";
import { savedMap } from "./view";

const NOTE = {
  note: { id: 1, title: "House", body: "找 [[Jay]] 看圖" },
  chunks: [],
  versions: [],
  links: [
    { title: "Jay", target: 2 },
    { title: "沒有這篇", target: null },
  ],
  backlinks: [
    { id: 4, title: "Kitchen" },
    { id: 10, title: "11-02 day" },
  ],
  similar: [
    { id: 3, title: "Lights", kind: "topic", score: 0.7 },
    { id: 2, title: "Jay", kind: "person", score: 0.7 },
  ],
} as unknown as NoteDetail;

beforeEach(() => {
  fakeCanvas();
  windowOf(1000, 600);
  vi.spyOn(api, "bots").mockResolvedValue([
    { id: 3, name: "小記", kind: "bot" } as Bot,
  ]);
  vi.spyOn(memoryApi, "map").mockResolvedValue(DATA);
  vi.spyOn(memoryApi, "note").mockResolvedValue(NOTE);
});
afterEach(() => {
  cleanup();
  localStorage.clear();
  location.hash = "";
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const found = (ids: number[]) =>
  vi.spyOn(memoryApi, "search").mockResolvedValue({
    stats: {} as never,
    notes: ids.map((id) => ({ id }) as never),
  });
const map = async () =>
  (await screen.findByLabelText(/^記憶地圖：/)) as HTMLCanvasElement;

describe("MapPage", () => {
  // FR-mem-35, FR-mem-30, FR-mem-38
  it("lights_up_and_lists_what_a_reply_used_and_what_a_search_finds", async () => {
    const search = found([8, 9]);
    render(<MapPage lit={[7]} />);
    const c = await map();
    // the journals wait until asked for
    expect(c.dataset.points).toBe("8");
    expect(c.dataset.lit).toBe("1");
    expect(screen.getByText("亮起 1 篇")).toBeTruthy();
    expect(screen.getByRole("button", { name: /Music/ })).toBeTruthy();
    fireEvent.change(screen.getByLabelText("在地圖上找"), {
      target: { value: "Move" },
    });
    expect(await screen.findByText("亮起 2 篇")).toBeTruthy();
    expect(search).toHaveBeenCalledWith("Move", undefined);
    // a journal it found shows, though its kind does not
    expect(c.dataset.points).toBe("9");
    fireEvent.click(screen.getByRole("button", { name: "關閉" }));
    await waitFor(() => expect(c.dataset.lit).toBe("0"));
    // where it was left is not touched by a visit from a reply
    expect(savedMap()).toEqual({});
  });

  it("says_when_a_search_finds_nothing_or_fails", async () => {
    vi.spyOn(memoryApi, "search").mockRejectedValue(new Error("x"));
    render(<MapPage lit={[]} />);
    await map();
    fireEvent.change(screen.getByLabelText("在地圖上找"), {
      target: { value: "?" },
    });
    expect(await screen.findByText("找不到相關的筆記")).toBeTruthy();
  });

  it("reads_a_note_beside_the_map_and_goes_on_to_the_next", async () => {
    found([1]);
    render(<MapPage lit={[]} />);
    await map();
    fireEvent.change(screen.getByLabelText("在地圖上找"), {
      target: { value: "裝潢" },
    });
    fireEvent.click(await screen.findByRole("button", { name: /House/ }));
    expect(await screen.findByText("找 Jay 看圖")).toBeTruthy();
    // linked and alike, each once; a link to no note is left out; journals folded
    expect(screen.getAllByRole("button", { name: /Jay/ })).toHaveLength(1);
    expect(screen.queryByText("沒有這篇")).toBeNull();
    expect(screen.queryByText("11-02 day")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "日誌 1" }));
    expect(screen.getByText("11-02 day")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "打開筆記" }));
    expect(location.hash).toBe("#/memory/1");
    fireEvent.click(screen.getByRole("button", { name: /Lights/ }));
    await waitFor(() => expect(memoryApi.note).toHaveBeenLastCalledWith(3));
    expect(savedMap().open).toBe(3);
  });

  it("says_when_the_note_is_gone", async () => {
    vi.spyOn(memoryApi, "note").mockRejectedValue(new Error("x"));
    localStorage.setItem("memory-map-view", '{"open":2}');
    render(<MapPage lit={[]} />);
    expect(await screen.findByText("找不到這篇筆記")).toBeTruthy();
  });

  // FR-mem-39: left and opened again, it is as it was
  it("comes_back_as_it_was_left", async () => {
    const first = render(<MapPage lit={[]} />);
    let c = await map();
    fireEvent.click(screen.getByRole("button", { name: /日誌/ }));
    expect(c.dataset.points).toBe("10");
    fireEvent.click(screen.getByRole("button", { name: "放大" }));
    fireEvent.keyDown(c, { key: "Enter" });
    await screen.findByText("打開筆記");
    const zoom = c.dataset.zoom;
    first.unmount();
    render(<MapPage lit={[]} />);
    c = await map();
    expect(c.dataset.points).toBe("10");
    await waitFor(() => expect(c.dataset.zoom).toBe(zoom));
    expect(await screen.findByText("打開筆記")).toBeTruthy();
  });

  it("the_seldom_used_settings_are_folded_away", async () => {
    render(<MapPage lit={[]} />);
    const c = await map();
    expect(screen.queryByRole("slider")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "顯示設定" }));
    const box = within(screen.getByRole("dialog", { name: "顯示設定" }));
    fireEvent.click(box.getByRole("switch"));
    expect(box.getByRole("switch").getAttribute("aria-checked")).toBe("true");
    fireEvent.change(box.getByLabelText("多像才算（60%）"), {
      target: { value: "80" },
    });
    expect(box.getByLabelText("多像才算（80%）")).toBeTruthy();
    fireEvent.change(box.getByLabelText(/^只看到/), { target: { value: "0" } });
    expect(c.dataset.points).toBe("1");
  });

  it("another_bot_has_its_own_map", async () => {
    render(<MapPage lit={[]} />);
    await map();
    await waitFor(() => pick("Bot", "小記"));
    await waitFor(() => expect(memoryApi.map).toHaveBeenLastCalledWith(3));
    expect(savedMap().bot).toBe("3");
  });

  it("on_a_phone_the_bot_is_among_the_settings", async () => {
    windowOf(390, 600, true);
    render(<MapPage lit={[]} />);
    await map();
    expect(screen.queryByLabelText("Bot")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "顯示設定" }));
    expect(screen.getByText("全部 Bot")).toBeTruthy();
  });

  it("says_when_there_are_no_notes_or_it_failed", async () => {
    vi.spyOn(memoryApi, "map").mockResolvedValueOnce({
      ...DATA,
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
});

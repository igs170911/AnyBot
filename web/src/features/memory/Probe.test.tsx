import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { memoryApi, type ProbeRow } from "../../lib/memoryApi";
import { Probe, stepText } from "./Probe";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function row(over: Partial<ProbeRow> = {}): ProbeRow {
  return {
    note_id: 7,
    chunk_id: 1,
    title: "王小明",
    heading: "聯絡",
    text: "手機 0912",
    text_rank: 1,
    coverage: 0.5,
    vec_rank: 2,
    similarity: 0.81,
    fused: 1.53,
    via: null,
    pinned: false,
    recent: true,
    stale: false,
    score: 1.6,
    place: 1,
    brought: true,
    ...over,
  };
}

describe("Probe", () => {
  // FR-mem-33
  it("shows_every_step_of_each_chunk", async () => {
    const probe = vi.spyOn(memoryApi, "probe").mockResolvedValue({
      meaning: { state: "ready" },
      min_score: 0.2,
      rows: [
        row(),
        row({
          chunk_id: 2,
          title: "阿傑",
          heading: "",
          brought: false,
          text_rank: null,
        }),
      ],
    });
    render(<Probe bot={3} />);
    fireEvent.click(screen.getByText("搜尋測試台"));
    const box = screen.getByLabelText("輸入一句話，看會找到哪些段落");
    fireEvent.change(box, { target: { value: "小明電話" } });
    fireEvent.click(screen.getByText("找找看"));
    expect(await screen.findByText("王小明 › 聯絡")).toBeTruthy();
    expect(probe).toHaveBeenCalledWith("小明電話", 3);
    expect(screen.getAllByText("會帶上")).toHaveLength(1);
    expect(screen.getAllByText(/意思排第 2（0\.81）/)).toHaveLength(2);
    expect(screen.getByText("阿傑").closest("a")?.getAttribute("href")).toBe(
      "#/memory/7",
    );
  });

  // FR-mem-33
  it("says_when_nothing_is_found_or_meaning_is_not_ready", async () => {
    vi.spyOn(memoryApi, "probe").mockResolvedValueOnce({
      meaning: { state: "waiting" },
      min_score: 0.2,
      rows: [],
    });
    render(<Probe />);
    fireEvent.click(screen.getByText("搜尋測試台"));
    fireEvent.change(screen.getByLabelText("輸入一句話，看會找到哪些段落"), {
      target: { value: "天氣" },
    });
    fireEvent.keyDown(screen.getByLabelText("輸入一句話，看會找到哪些段落"), {
      key: "Enter",
    });
    expect(await screen.findByText("什麼都沒找到")).toBeTruthy();
  });

  it("a_failed_search_can_be_tried_again", async () => {
    vi.spyOn(memoryApi, "probe").mockRejectedValue(new Error("x"));
    render(<Probe />);
    fireEvent.click(screen.getByText("搜尋測試台"));
    fireEvent.change(screen.getByLabelText("輸入一句話，看會找到哪些段落"), {
      target: { value: "天氣" },
    });
    fireEvent.click(screen.getByText("找找看"));
    expect(await screen.findByText("沒找成")).toBeTruthy();
  });

  it("names_the_steps", () => {
    const s = stepText(
      row({ via: "合約", pinned: true, stale: true, vec_rank: null }),
    );
    expect(s).toContain("合併 1.53");
    expect(s).toContain("分數 1.60");
    expect(s.some((x) => x.includes("意思排第"))).toBe(false);
    expect(s.some((x) => x.includes("合約"))).toBe(true);
  });
});

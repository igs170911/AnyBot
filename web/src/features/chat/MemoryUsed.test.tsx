import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MemoryUse } from "../../lib/api";
import { memoryApi } from "../../lib/memoryApi";
import { MemoryUsed, whyText } from "./MemoryUsed";

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const use = (over: Partial<MemoryUse> = {}): MemoryUse => ({
  note_id: 7,
  title: "A 公司",
  chunk_id: 1,
  heading: "聯絡人",
  text: "王小明負責合約",
  place: 1,
  score: 0.8,
  text_rank: 2,
  coverage: 0.5,
  via: null,
  pinned: false,
  recent: true,
  stale: false,
  ...over,
});

describe("MemoryUsed", () => {
  // FR-mem-29
  it("says_how_many_and_lists_each_with_why_when_opened", () => {
    render(<MemoryUsed items={[use(), use({ chunk_id: 2, via: "王小明" })]} />);
    fireEvent.click(screen.getByText("用了 2 段記憶"));
    expect(screen.getAllByText(/A 公司 › 聯絡人/)).toHaveLength(2);
    expect(screen.getAllByText(/字詞排第 2/).length).toBeGreaterThan(0);
    expect(screen.getByText(/順著〔王小明〕的連結/)).toBeTruthy();
    expect(screen.getAllByRole("link")[0]?.getAttribute("href")).toBe(
      "#/memory/7",
    );
  });

  it("names_the_reasons", () => {
    const why = whyText(
      use({ text_rank: null, via: "X", pinned: true, stale: true }),
    );
    expect(why).toContain("第 1 名");
    expect(why.some((w) => w.includes("釘選"))).toBe(true);
    expect(why.some((w) => w.includes("字詞排第"))).toBe(false);
    expect(why.some((w) => w.includes("（以前）"))).toBe(true);
  });

  // FR-mem-30
  it("opens_the_map_with_the_notes_lit_up", () => {
    render(<MemoryUsed items={[use(), use({ chunk_id: 2 })]} />);
    fireEvent.click(screen.getByText("用了 2 段記憶"));
    fireEvent.click(screen.getByText("在地圖上看"));
    expect(location.hash).toBe("#/memory/map/7");
  });

  // FR-mem-14, FR-mem-29
  it("says_when_meaning_found_it", () => {
    const why = whyText(
      use({ text_rank: null, vec_rank: 2, similarity: 0.71 }),
    );
    expect(why).toContain("意思排第 2（0.71）");
  });

  // FR-mem-29
  it("edits_a_note_in_place", async () => {
    vi.spyOn(memoryApi, "note").mockResolvedValue({
      note: { id: 7, body: "舊內文", revision: 4 },
    } as never);
    const update = vi.spyOn(memoryApi, "update").mockResolvedValue({} as never);
    render(<MemoryUsed items={[use()]} />);
    fireEvent.click(screen.getByText("用了 1 段記憶"));
    fireEvent.click(screen.getByLabelText("編輯"));
    const box = await screen.findByDisplayValue("舊內文");
    fireEvent.change(box, { target: { value: "新內文" } });
    fireEvent.click(screen.getByText("儲存"));
    await vi.waitFor(() =>
      expect(update).toHaveBeenCalledWith(7, {
        body: "新內文",
        expected_revision: 4,
      }),
    );
  });

  // FR-mem-29
  it("deletes_a_note_after_asking", async () => {
    const remove = vi
      .spyOn(memoryApi, "remove")
      .mockResolvedValue({ ok: true });
    vi.spyOn(memoryApi, "note").mockRejectedValue(new Error("gone"));
    render(<MemoryUsed items={[use()]} />);
    fireEvent.click(screen.getByText("用了 1 段記憶"));
    fireEvent.click(screen.getByLabelText("更多"));
    fireEvent.click(screen.getByText("刪除"));
    fireEvent.click(screen.getAllByText("刪除").at(-1) as HTMLElement);
    await vi.waitFor(() => expect(remove).toHaveBeenCalledWith(7));
    await vi.waitFor(() => expect(screen.queryByLabelText("編輯")).toBeNull());
  });
});

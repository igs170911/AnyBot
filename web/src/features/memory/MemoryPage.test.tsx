import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { api } from "../../lib/api";
import { bot } from "../../lib/fixtures.testutil";
import {
  type MemoryList,
  memoryApi,
  type NoteSummary,
} from "../../lib/memoryApi";
import { pick } from "../../ui/select.testutil";
import { MemoryPage } from "./MemoryPage";
import { MemoryRoute } from "./MemoryRoute";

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

const note = (over: Partial<NoteSummary> = {}): NoteSummary => ({
  id: 1,
  title: "王小明",
  kind: "person",
  scope: "all",
  owner_bot: null,
  by: "bot",
  pinned: false,
  uses: 0,
  used_ms: null,
  created_ms: 1,
  updated_ms: 1,
  deleted_ms: null,
  chunks: 1,
  preview: "A 公司負責合約",
  ...over,
});

const list = (notes: NoteSummary[]): MemoryList => ({
  stats: {
    notes: notes.length,
    chunks: 3,
    pinned: 0,
    deleted: 0,
    pinned_tokens: 120,
    pinned_budget: 2000,
  },
  notes,
});

function setup(
  notes: NoteSummary[] = [
    note(),
    note({ id: 2, title: "咖啡", kind: "topic" }),
  ],
) {
  vi.spyOn(api, "bots").mockResolvedValue([
    { id: 4, name: "甲Bot", kind: "bot" },
    { id: 5, name: "乙Bot", kind: "bot" },
  ] as never);
  const listing = vi.spyOn(memoryApi, "list").mockResolvedValue(list(notes));
  vi.spyOn(memoryApi, "suggestions").mockResolvedValue({
    similar: [
      { a: { id: 1, title: "王小明" }, b: { id: 3, title: "王小明二" } },
    ],
    idle: [],
  });
  return listing;
}

describe("MemoryPage", () => {
  it("bots_that_cannot_be_read_are_said_instead_of_no_memory", async () => {
    vi.spyOn(memoryApi, "list").mockResolvedValue(list([note()]));
    vi.spyOn(memoryApi, "suggestions").mockResolvedValue({
      similar: [],
      idle: [],
    });
    vi.spyOn(api, "bots")
      .mockRejectedValueOnce(new Error("busy"))
      .mockResolvedValue([bot(1)]);
    render(<MemoryPage />);
    await screen.findByText(t("bots.loadFailed"));
    expect(screen.queryByText(t("memory.list.empty"))).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
    await screen.findByText("王小明");
  });

  // FR-mem-31
  it("switching_the_side_fetches_the_totals_and_suggestions_again", async () => {
    setup();
    const tidy = vi.mocked(memoryApi.suggestions);
    render(<MemoryPage bot={4} />);
    await screen.findByText("王小明");
    await waitFor(() =>
      expect(tidy).toHaveBeenLastCalledWith({ side: "own", bot: 4 }),
    );
    fireEvent.click(screen.getByText("關於你（所有 Bot 共用）"));
    await waitFor(() =>
      expect(tidy).toHaveBeenLastCalledWith({ side: "shared" }),
    );
    expect(memoryApi.list).toHaveBeenLastCalledWith(
      { side: "shared" },
      expect.anything(),
    );
  });

  // INV-mem-7
  it("a_note_with_no_room_says_so_and_the_totals_explain_it", async () => {
    setup([
      note({ pinned: true, left_out: true }),
      note({ id: 2, title: "咖啡", pinned: true }),
    ]);
    render(<MemoryPage />);
    expect(await screen.findByText("放不下")).toBeTruthy();
    expect(screen.getAllByText("釘選").length).toBeGreaterThan(0);
    expect(screen.getByText(/提到時才找出來/)).toBeTruthy();
  });

  // FR-mem-31
  it("lists_the_notes_with_how_many_on_top_and_no_token_counts", async () => {
    setup();
    render(<MemoryPage />);
    expect(await screen.findByText("王小明")).toBeTruthy();
    expect(screen.getByText("咖啡")).toBeTruthy();
    expect(screen.getByText("2 篇")).toBeTruthy();
    expect(screen.queryByText(/token/)).toBeNull();
  });

  // FR-mem-31
  it("a_sentence_typed_at_the_top_is_remembered_with_its_first_line_as_the_title", async () => {
    setup();
    const create = vi.spyOn(memoryApi, "create").mockResolvedValue(note());
    render(<MemoryPage />);
    await screen.findByText("王小明");
    fireEvent.change(screen.getByLabelText("新增一條要記得的事"), {
      target: { value: "喜歡靠窗的座位" },
    });
    fireEvent.click(screen.getByText("記住"));
    await vi.waitFor(() =>
      expect(create).toHaveBeenCalledWith(
        "喜歡靠窗的座位",
        "喜歡靠窗的座位",
        4,
      ),
    );
  });

  // FR-mem-31
  it("the_top_switch_asks_for_the_bots_own_notes_or_the_shared_ones_and_a_new_note_goes_to_the_side_shown", async () => {
    const listing = setup();
    const create = vi.spyOn(memoryApi, "create").mockResolvedValue(note());
    render(<MemoryPage bot={5} />);
    await vi.waitFor(() =>
      expect(listing).toHaveBeenLastCalledWith(
        { side: "own", bot: 5 },
        expect.anything(),
      ),
    );
    fireEvent.change(screen.getByLabelText("新增一條要記得的事"), {
      target: { value: "只有乙知道" },
    });
    fireEvent.click(screen.getByText("記住"));
    await vi.waitFor(() =>
      expect(create).toHaveBeenCalledWith("只有乙知道", "只有乙知道", 5),
    );
    pick("Bot", "甲Bot");
    await vi.waitFor(() =>
      expect(listing).toHaveBeenLastCalledWith(
        { side: "own", bot: 4 },
        expect.anything(),
      ),
    );
    fireEvent.click(screen.getByText("關於你（所有 Bot 共用）"));
    await vi.waitFor(() =>
      expect(listing).toHaveBeenLastCalledWith(
        { side: "shared" },
        expect.anything(),
      ),
    );
    fireEvent.change(screen.getByLabelText("新增一條要記得的事"), {
      target: { value: "大家都知道" },
    });
    fireEvent.click(screen.getByText("記住"));
    await vi.waitFor(() =>
      expect(create).toHaveBeenLastCalledWith(
        "大家都知道",
        "大家都知道",
        undefined,
      ),
    );
  });

  // FR-mem-31
  it("filters_ask_the_server", async () => {
    const listing = setup();
    render(<MemoryPage />);
    await screen.findByText("王小明");
    pick("種類", "人");
    await vi.waitFor(() =>
      expect(listing).toHaveBeenLastCalledWith(
        expect.anything(),
        expect.objectContaining({ kind: "person" }),
      ),
    );
  });

  // FR-mem-34
  it("an_alike_pair_can_be_merged_keeping_the_newer_or_both_kept", async () => {
    setup();
    const merge = vi.spyOn(memoryApi, "merge").mockResolvedValue(note());
    const keep = vi
      .spyOn(memoryApi, "keepBoth")
      .mockResolvedValue({ ok: true });
    render(<MemoryPage />);
    fireEvent.click(await screen.findByText("整理建議（1）"));
    fireEvent.click(screen.getByLabelText("合併（留下較新的）"));
    await vi.waitFor(() => expect(merge).toHaveBeenCalledWith(3, 1));
    const more = screen.getAllByLabelText("更多");
    fireEvent.click(more[0] as HTMLElement);
    fireEvent.click(screen.getByText("兩條都留著"));
    await vi.waitFor(() => expect(keep).toHaveBeenCalledWith(1, 3));
  });

  // FR-mem-31
  it("an_empty_memory_says_so", async () => {
    setup([]);
    render(<MemoryPage />);
    expect(await screen.findByText(/還沒有記憶/)).toBeTruthy();
  });
});

describe("MemoryPage search by meaning", () => {
  // FR-mem-10: the state shows and is looked at again until it is ready
  it("shows_the_state_and_looks_again_until_ready", async () => {
    const listing = setup();
    const at = (state: "indexing" | "ready") => ({
      ...list([note()]),
      stats: {
        ...list([note()]).stats,
        meaning: { state, done: state === "ready" ? 3 : 1, total: 3 },
      },
    });
    listing
      .mockResolvedValueOnce(at("indexing"))
      .mockResolvedValue(at("ready"));
    render(<MemoryPage />);
    expect(await screen.findByText(/意思搜尋：建索引 1／3 段/)).toBeTruthy();
    // once ready there is nothing to say about it
    await waitFor(() => expect(screen.queryByText(/意思搜尋/)).toBeNull(), {
      timeout: 5000,
    });
    expect(listing).toHaveBeenCalledTimes(2);
  });

  it("says_when_the_pinned_notes_cost_too_much", async () => {
    const over = list([note()]);
    setup().mockResolvedValue({
      ...over,
      stats: { ...over.stats, pinned_tokens: 9000 },
    });
    render(<MemoryPage />);
    expect(await screen.findByText(/釘選的太多/)).toBeTruthy();
  });
});

it("retains the shared collection and kind filter after reading a note", async () => {
  const listing = setup();
  const original = location.href;
  vi.spyOn(memoryApi, "note").mockRejectedValue(new Error("offline"));
  try {
    history.replaceState(null, "", "#/memory");
    const view = render(<MemoryRoute />);
    await screen.findByText("王小明");
    fireEvent.click(screen.getByText("關於你（所有 Bot 共用）"));
    pick("種類", "人");
    history.replaceState(null, "", "#/memory/1");
    view.rerender(<MemoryRoute />);
    await waitFor(() => expect(memoryApi.note).toHaveBeenCalledWith(1));
    listing.mockClear();
    history.replaceState(null, "", "#/memory");
    view.rerender(<MemoryRoute />);
    await waitFor(() =>
      expect(listing).toHaveBeenLastCalledWith(
        { side: "shared" },
        expect.objectContaining({ kind: "person" }),
      ),
    );
  } finally {
    history.replaceState(null, "", original);
  }
});

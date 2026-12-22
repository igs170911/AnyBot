import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import type { NoteDetail } from "../../lib/memoryApi";
import { stubBrowser } from "../../ui/browser.testutil";
import { pick } from "../../ui/select.testutil";
import { currentToasts, resetToasts } from "../../ui/toastStore";
import { MemoryPage } from "./MemoryPage";
import { NotePage } from "./NotePage";

beforeEach(() => {
  stubBrowser();
  window.location.hash = "#/memory/7";
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

/** A memory with one note, which changes as the pages ask. */
function memory(extra: Record<string, unknown> = {}) {
  let note: NoteDetail["note"] = {
    id: 7,
    title: "王小明",
    kind: "person",
    scope: "all",
    owner_bot: null,
    by: "bot",
    pinned: false,
    uses: 2,
    used_ms: 1,
    created_ms: 1,
    updated_ms: 2,
    deleted_ms: null,
    chunks: 1,
    preview: "電話 0912",
    body: "電話 0912",
  };
  const stats = { notes: 1, chunks: 1, pinned: 0, deleted: 0 };
  return fakeApi({
    "GET /bots": { bots: [] },
    "GET /memory/suggestions": { similar: [], idle: [] },
    "GET /memory": (_b: unknown, _p: unknown, url: URL) => ({
      stats: { ...stats, pinned_tokens: 1, pinned_budget: 2 },
      notes:
        (url.searchParams.get("deleted") === "true") ===
        (note.deleted_ms !== null)
          ? [note]
          : [],
    }),
    "GET /memory/embedder": () => reply(500),
    "GET /memory/:id": () => ({
      note,
      chunks: [
        {
          id: 1,
          idx: 0,
          heading: "",
          body: note.body,
          stale: false,
          sources: [],
        },
      ],
      versions: [],
      links: [],
      backlinks: [],
    }),
    "PUT /memory/:id": (b: unknown) => {
      note = { ...note, ...(b as object) };
      return note;
    },
    "POST /memory/:id/delete": () => {
      note = { ...note, deleted_ms: 5 };
      return { ok: true };
    },
    "POST /memory/:id/restore": () => {
      note = { ...note, deleted_ms: null };
      return { ok: true };
    },
    ...extra,
  });
}

const more = async (item: string) => {
  fireEvent.click(await screen.findByRole("button", { name: "更多" }));
  fireEvent.click(screen.getByRole("menuitem", { name: item }));
};
const pinned = () =>
  screen.findByRole("switch", { name: "釘選" }) as Promise<HTMLElement>;

describe("one note's page", () => {
  // FR-mem-32
  it("pins the note and changes its kind, and shows how it is now", async () => {
    const api = memory();
    render(<NotePage id={7} />);
    expect((await pinned()).getAttribute("aria-checked")).toBe("false");
    fireEvent.click(await pinned());
    await waitFor(async () =>
      expect((await pinned()).getAttribute("aria-checked")).toBe("true"),
    );
    pick("種類", "主題");
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "種類" }).textContent).toBe(
        "主題",
      ),
    );
    expect(api.called("PUT /memory/:id").map((c) => c.body)).toEqual([
      { pinned: true },
      { kind: "topic" },
    ]);
  });

  it("keeps the text as it was when the edit is cancelled", async () => {
    const api = memory();
    render(<NotePage id={7} />);
    fireEvent.click(await screen.findByRole("button", { name: "編輯" }));
    fireEvent.change(screen.getByRole("textbox", { name: "內文" }), {
      target: { value: "寫錯了" },
    });
    fireEvent.click(screen.getByRole("button", { name: "取消" }));
    expect(screen.getByText("電話 0912")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "編輯" }));
    expect(screen.getByDisplayValue("電話 0912")).toBeTruthy();
    expect(api.called("PUT /memory/:id")).toEqual([]);
  });

  it("keeps what was written when it could not be saved", async () => {
    memory({ "PUT /memory/:id": () => reply(500, { error: "x" }) });
    render(<NotePage id={7} />);
    fireEvent.click(await screen.findByRole("button", { name: "編輯" }));
    fireEvent.change(screen.getByRole("textbox", { name: "內文" }), {
      target: { value: "電話 0933" },
    });
    fireEvent.click(screen.getByRole("button", { name: "儲存" }));
    await waitFor(() => expect(currentToasts()).toHaveLength(1));
    expect(screen.getByDisplayValue("電話 0933")).toBeTruthy();
  });

  // FR-mem-32
  it("asks before deleting, goes back to the list, and 復原 brings it back", async () => {
    const api = memory();
    render(<NotePage id={7} />);
    await more("刪除");
    expect(screen.getByText("刪除「王小明」？")).toBeTruthy();
    expect(api.called("POST /memory/:id/delete")).toEqual([]);
    fireEvent.click(screen.getByRole("button", { name: "刪除" }));
    await waitFor(() => expect(window.location.hash).toBe("#/memory"));
    expect(api.called("POST /memory/:id/delete")).toHaveLength(1);
    currentToasts()[0].undo?.();
    await waitFor(() =>
      expect(api.called("POST /memory/:id/restore")).toHaveLength(1),
    );
  });

  it("stays on the note when it could not be deleted", async () => {
    memory({ "POST /memory/:id/delete": () => reply(500, { error: "x" }) });
    render(<NotePage id={7} />);
    await more("刪除");
    fireEvent.click(screen.getByRole("button", { name: "刪除" }));
    await waitFor(() => expect(currentToasts()).toHaveLength(1));
    expect(currentToasts()[0].undo).toBeUndefined();
    expect(window.location.hash).toBe("#/memory/7");
  });
});

describe("a note in the list", () => {
  it("is pinned and let go from its menu", async () => {
    const api = memory();
    render(<MemoryPage />);
    fireEvent.click(screen.getByRole("radio", { name: /共用/ }));
    await more("釘選");
    await more("取消釘選");
    await waitFor(() =>
      expect(api.called("PUT /memory/:id").map((c) => c.body)).toEqual([
        { pinned: true },
        { pinned: false },
      ]),
    );
  });

  // FR-mem-32
  it("goes to the recently deleted, and can be restored from there", async () => {
    memory();
    render(<MemoryPage />);
    fireEvent.click(screen.getByRole("radio", { name: /共用/ }));
    await more("刪除");
    fireEvent.click(screen.getByRole("button", { name: "刪除" }));
    await waitFor(() => expect(screen.queryByText("王小明")).toBeNull());
    pick("顯示", "最近刪除");
    expect(await screen.findByText("王小明")).toBeTruthy();
    expect(screen.queryByRole("link", { name: /王小明/ })).toBeNull();
    await more("還原");
    await waitFor(() => expect(screen.queryByText("王小明")).toBeNull());
    pick("顯示", "全部");
    expect(await screen.findByRole("link", { name: /王小明/ })).toBeTruthy();
  });
});

import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { ApiError } from "../../lib/api";
import { emit } from "../../lib/events.testutil";
import { memoryApi, type NoteDetail } from "../../lib/memoryApi";
import "../../ui/select.testutil";
import { currentToasts, resetToasts } from "../../ui/toastStore";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

import { NotePage } from "./NotePage";

afterEach(() => {
  cleanup();
  resetToasts();
  vi.restoreAllMocks();
});

const detail: NoteDetail = {
  note: {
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
    preview: "",
    body: "電話 0912",
    revision: 2,
  },
  chunks: [
    {
      id: 1,
      idx: 0,
      heading: "聯絡",
      body: "電話 0912",
      stale: false,
      sources: [{ seq: 42, thread_id: 9, bot_id: 3 }],
    },
  ],
  versions: [
    {
      id: 2,
      body: "電話 0912",
      author: "user",
      message_seq: null,
      created_ms: 2,
      diff: [
        { op: "-", text: "電話 0988" },
        { op: "+", text: "電話 0912" },
      ],
    },
    {
      id: 1,
      body: "電話 0988",
      author: "bot",
      message_seq: 42,
      created_ms: 1,
      diff: [{ op: "+", text: "電話 0988" }],
    },
  ],
  links: [{ title: "A 公司", target: 8 }],
  backlinks: [{ id: 5, title: "合約" }],
};

describe("NotePage", () => {
  // FR-mem-32
  it("shows_the_text_with_its_source_the_links_and_the_backlinks", async () => {
    vi.spyOn(memoryApi, "note").mockResolvedValue(detail);
    render(<NotePage id={7} />);
    expect(await screen.findByText("聯絡")).toBeTruthy();
    expect(screen.getByText(/出處 #42/).getAttribute("href")).toBe(
      "#/chat/3/9/42",
    );
    expect(screen.getByText("A 公司").closest("a")?.getAttribute("href")).toBe(
      "#/memory/8",
    );
    expect(screen.getByText("合約").closest("a")?.getAttribute("href")).toBe(
      "#/memory/5",
    );
  });

  // FR-mem-32
  it("lists_the_notes_nearest_in_meaning", async () => {
    vi.spyOn(memoryApi, "note").mockResolvedValue({
      ...detail,
      similar: [{ id: 11, title: "阿傑", kind: "person", score: 0.83 }],
    });
    render(<NotePage id={7} />);
    expect(await screen.findByText("意思相近")).toBeTruthy();
    expect(screen.getByText("阿傑").closest("a")?.getAttribute("href")).toBe(
      "#/memory/11",
    );
    expect(screen.getByText(/0\.83/)).toBeTruthy();
  });

  // FR-mem-32
  it("each_version_shows_what_it_changed", async () => {
    vi.spyOn(memoryApi, "note").mockResolvedValue(detail);
    const { container } = render(<NotePage id={7} />);
    await screen.findByText("聯絡");
    expect(screen.getByText(/第 2 版/)).toBeTruthy();
    expect(container.querySelector(".ui-diff .del")?.textContent).toContain(
      "0988",
    );
    expect(container.querySelector(".ui-diff .add")?.textContent).toContain(
      "0912",
    );
    fireEvent.click(screen.getByText(/第 1 版/));
    expect(container.querySelectorAll(".ui-diff").length).toBe(2);
  });

  // FR-mem-32
  it("leaving_the_box_saves_the_text", async () => {
    vi.spyOn(memoryApi, "note").mockResolvedValue(detail);
    const update = vi.spyOn(memoryApi, "update").mockResolvedValue({} as never);
    render(<NotePage id={7} />);
    await screen.findByText("聯絡");
    fireEvent.click(screen.getByText("編輯"));
    fireEvent.change(screen.getByDisplayValue("電話 0912"), {
      target: { value: "電話 0933" },
    });
    // another window taking the focus is not leaving
    const focus = vi.spyOn(document, "hasFocus").mockReturnValue(false);
    fireEvent.blur(screen.getByDisplayValue("電話 0933"));
    expect(update).not.toHaveBeenCalled();
    focus.mockReturnValue(true);
    fireEvent.blur(screen.getByDisplayValue("電話 0933"));
    await vi.waitFor(() =>
      expect(update).toHaveBeenCalledWith(7, {
        body: "電話 0933",
        expected_revision: 2,
      }),
    );
    await vi.waitFor(() =>
      expect(screen.queryByLabelText(t("memory.note.body"))).toBeNull(),
    );
  });

  it("esc_gives_the_change_up_and_an_unchanged_text_is_not_saved", async () => {
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    vi.spyOn(memoryApi, "note").mockResolvedValue(detail);
    const update = vi.spyOn(memoryApi, "update").mockResolvedValue({} as never);
    render(<NotePage id={7} />);
    await screen.findByText("聯絡");
    const box = () => screen.getByLabelText(t("memory.note.body"));
    fireEvent.click(screen.getByText("編輯"));
    fireEvent.change(box(), { target: { value: "oops" } });
    fireEvent.keyDown(box(), { key: "Escape" });
    expect(screen.queryByLabelText(t("memory.note.body"))).toBeNull();
    fireEvent.click(screen.getByText("編輯"));
    expect(box()).toHaveProperty("value", "電話 0912");
    fireEvent.blur(box());
    expect(screen.queryByLabelText(t("memory.note.body"))).toBeNull();
    expect(update).not.toHaveBeenCalled();
  });

  it("going_to_another_page_saves_what_was_typed", async () => {
    vi.spyOn(memoryApi, "note").mockResolvedValue(detail);
    const update = vi.spyOn(memoryApi, "update").mockResolvedValue({} as never);
    const page = render(<NotePage id={7} />);
    await screen.findByText("聯絡");
    fireEvent.click(screen.getByText("編輯"));
    fireEvent.change(screen.getByLabelText(t("memory.note.body")), {
      target: { value: "half" },
    });
    page.unmount();
    expect(update).toHaveBeenCalledWith(7, {
      body: "half",
      expected_revision: 2,
    });
  });

  // INV-note-3
  it("words_that_could_not_be_saved_on_the_way_out_are_there_when_it_opens_again", async () => {
    vi.spyOn(memoryApi, "note").mockResolvedValue(detail);
    const update = vi
      .spyOn(memoryApi, "update")
      .mockRejectedValueOnce(new Error("offline"))
      .mockResolvedValue({} as never);
    const page = render(<NotePage id={7} />);
    await screen.findByText("聯絡");
    fireEvent.click(screen.getByText("編輯"));
    fireEvent.change(screen.getByLabelText(t("memory.note.body")), {
      target: { value: "mine" },
    });
    page.unmount();
    await vi.waitFor(() => expect(currentToasts()[0]?.retry).toBeDefined());
    const next = render(<NotePage id={7} />);
    expect(await screen.findByLabelText(t("memory.note.body"))).toHaveProperty(
      "value",
      "mine",
    );
    next.unmount();
    await vi.waitFor(() => expect(update).toHaveBeenCalledTimes(2));
    render(<NotePage id={7} />);
    expect(await screen.findByText("聯絡")).toBeTruthy();
  });

  // INV-note-3
  it("words_that_met_another_change_after_the_page_was_gone_are_there_when_it_opens_again", async () => {
    const read = vi.spyOn(memoryApi, "note").mockResolvedValue(detail);
    const update = vi
      .spyOn(memoryApi, "update")
      .mockRejectedValueOnce(new ApiError(409, "conflict"));
    const page = render(<NotePage id={7} />);
    await screen.findByText("聯絡");
    fireEvent.click(screen.getByText("編輯"));
    fireEvent.change(screen.getByLabelText(t("memory.note.body")), {
      target: { value: "mine" },
    });
    read.mockResolvedValue({
      ...detail,
      note: { ...detail.note, body: "theirs", revision: 3 },
    });
    page.unmount();
    await vi.waitFor(() =>
      expect(currentToasts()[0]?.text).toBe(t("memory.conflict.left")),
    );
    currentToasts()[0]?.open?.();
    expect(location.hash).toBe("#/memory/7");
    // it stays there however often the page is left without a choice
    render(<NotePage id={7} />).unmount();
    render(<NotePage id={7} />);
    expect(await screen.findByText(t("memory.conflict.changed"))).toBeTruthy();
    expect(screen.getByLabelText(t("memory.note.body"))).toHaveProperty(
      "value",
      "mine",
    );
    update.mockResolvedValue({} as never);
    fireEvent.click(screen.getByText(t("memory.conflict.mine")));
    await vi.waitFor(() =>
      expect(update).toHaveBeenLastCalledWith(7, {
        body: "mine",
        expected_revision: 3,
      }),
    );
  });

  it("a_note_changed_while_it_is_edited_is_not_covered_even_when_the_page_read_it_again", async () => {
    const theirs = {
      ...detail,
      note: { ...detail.note, body: "theirs", revision: 3 },
    };
    const read = vi.spyOn(memoryApi, "note").mockResolvedValue(detail);
    const update = vi
      .spyOn(memoryApi, "update")
      .mockImplementation(async (_id, p) => {
        if (p.expected_revision !== 3) throw new ApiError(409, "conflict");
        return {} as never;
      });
    render(<NotePage id={7} />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("memory.edit") }),
    );
    const box = () => screen.getByLabelText(t("memory.note.body"));
    fireEvent.change(box(), { target: { value: "mine" } });
    read.mockResolvedValue(theirs);
    await act(async () => emit("memory.changed", {}));
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    fireEvent.blur(box());
    await screen.findByText(t("memory.conflict.changed"));
    expect(box()).toHaveProperty("value", "mine");
    fireEvent.click(screen.getByText(t("memory.conflict.look")));
    expect(screen.getByLabelText(t("memory.conflict.latest"))).toHaveProperty(
      "value",
      "theirs",
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("memory.conflict.mine") }),
    );
    await vi.waitFor(() =>
      expect(screen.queryByLabelText(t("memory.note.body"))).toBeNull(),
    );
    expect(update).toHaveBeenLastCalledWith(7, {
      body: "mine",
      expected_revision: 3,
    });
  });

  it("a_missing_note_says_so", async () => {
    vi.spyOn(memoryApi, "note").mockRejectedValue(
      new ApiError(404, "no", "not_found_note"),
    );
    render(<NotePage id={7} />);
    expect(await screen.findByText("找不到這篇筆記")).toBeTruthy();
  });

  it("a_note_that_cannot_be_read_now_is_not_called_missing_and_opens_after_retry", async () => {
    const read = vi
      .spyOn(memoryApi, "note")
      .mockRejectedValueOnce(new ApiError(500, "busy"))
      .mockResolvedValue(detail);
    render(<NotePage id={7} />);
    await screen.findByText(t("memory.note.loadFailed"));
    expect(screen.queryByText(t("memory.note.gone"))).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
    await screen.findByText("聯絡");
    expect(read).toHaveBeenCalledTimes(2);
  });

  for (const status of [500, 404])
    it(`words_being_typed_stay_when_reading_the_note_again_fails_(${status})`, async () => {
      const read = vi.spyOn(memoryApi, "note").mockResolvedValue(detail);
      vi.spyOn(memoryApi, "update").mockResolvedValue({} as never);
      render(<NotePage id={7} />);
      fireEvent.click(
        await screen.findByRole("button", { name: t("memory.edit") }),
      );
      const box = screen.getByLabelText(
        t("memory.note.body"),
      ) as HTMLTextAreaElement;
      fireEvent.change(box, { target: { value: "half a sentence" } });
      read.mockRejectedValue(new ApiError(status, "x"));
      act(() => emit("memory.changed"));
      await screen.findByRole("alert");
      expect(document.contains(box)).toBe(true);
      expect(box.value).toBe("half a sentence");
    });
});

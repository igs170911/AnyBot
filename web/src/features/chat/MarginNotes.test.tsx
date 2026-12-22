import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { MarginNote } from "../../lib/chatTypes";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { memoryApi } from "../../lib/memoryApi";
import { MarginNotes, noteLine, undoNote } from "./MarginNotes";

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

const note = (over: Partial<MarginNote> = {}): MarginNote => ({
  note_id: 3,
  title: "王小明",
  action: "update",
  version: 5,
  before: 4,
  text: "電話 0912",
  ...over,
});

describe("MarginNotes", () => {
  it("says_what_was_done_to_each_note", () => {
    expect(noteLine(note({ action: "add" }))).toBe("記下了「王小明」");
    expect(noteLine(note({ action: "stale" }))).toContain("以前");
  });

  // FR-mem-27
  it("undoing_a_new_note_deletes_it", async () => {
    const remove = vi
      .spyOn(memoryApi, "remove")
      .mockResolvedValue({ ok: true });
    await undoNote(note({ action: "add", before: null }));
    expect(remove).toHaveBeenCalledWith(3);
  });

  // FR-mem-27
  it("undoing_a_change_writes_the_earlier_version_back", async () => {
    vi.spyOn(memoryApi, "note").mockResolvedValue({
      note: { revision: 7 },
      versions: [
        { id: 5, body: "電話 0912" },
        { id: 4, body: "電話 0988" },
      ],
    } as never);
    const update = vi.spyOn(memoryApi, "update").mockResolvedValue({} as never);
    await undoNote(note());
    expect(update).toHaveBeenCalledWith(3, {
      body: "電話 0988",
      expected_revision: 7,
    });
  });

  it("undoing_never_goes_over_what_was_written_after_it", async () => {
    vi.spyOn(memoryApi, "note").mockResolvedValue({
      note: { revision: 8 },
      versions: [
        { id: 9, body: "電話 0933，下午才接" },
        { id: 5, body: "電話 0912" },
        { id: 4, body: "電話 0988" },
      ],
    } as never);
    const update = vi.spyOn(memoryApi, "update").mockResolvedValue({} as never);
    await expect(undoNote(note())).rejects.toThrow(
      t("memory.margin.changedSince"),
    );
    expect(update).not.toHaveBeenCalled();
  });

  // FR-mem-27
  it("many_notes_are_one_line_that_opens", () => {
    render(
      <MarginNotes items={[note(), note({ note_id: 4, title: "咖啡" })]} />,
    );
    expect(screen.queryByText("改了「王小明」")).toBeNull();
    fireEvent.click(screen.getByText("記下了 2 件事"));
    expect(screen.getByText("改了「王小明」")).toBeTruthy();
    expect(screen.getByText("改了「咖啡」")).toBeTruthy();
  });

  it("one_note_shows_its_line_at_once_and_undo_is_in_the_menu", async () => {
    const remove = vi
      .spyOn(memoryApi, "remove")
      .mockResolvedValue({ ok: true });
    render(<MarginNotes items={[note({ action: "add", before: null })]} />);
    fireEvent.click(screen.getByLabelText("更多"));
    fireEvent.click(screen.getByText("撤銷"));
    await vi.waitFor(() => expect(remove).toHaveBeenCalledWith(3));
    await vi.waitFor(() => expect(screen.getByText(/已撤銷/)).toBeTruthy());
  });

  // FR-rule-17
  it("a_candidate_rule_the_tidying_found_is_asked_about_on_its_card", async () => {
    fakeApi({
      "GET /gate/rules/:id/one": {
        id: 8,
        bot_id: 1,
        category: "text",
        action: "emoji",
        target: "*",
        machine: "*",
        result: "allow",
        note: "",
        enabled: true,
        hits: 0,
        last_hit_ms: null,
        phase: "reply",
        how: "fix",
        replace: "",
        status: "candidate",
        version: 1,
        can_restore: false,
        cases: ["a", "b", "c"],
      },
    });
    render(
      <MarginNotes
        items={[
          note({
            note_id: 8,
            action: "rule",
            text: "他不要 emoji",
            version: null,
            before: null,
          }),
        ]}
      />,
    );
    expect(await screen.findByText(/他不要 emoji/)).toBeTruthy();
    expect(
      screen.getByRole("button", { name: t("gate.text.yes") }),
    ).toBeTruthy();
  });

  // M4-29.5
  it("a_learned_skill_is_one_line_that_opens_the_skill", () => {
    const learned = note({
      note_id: 12,
      title: "shop 註冊",
      action: "skill",
      text: "學會在 shop 註冊",
      version: 1,
      before: null,
    });
    expect(noteLine(learned)).toBe("學會在 shop 註冊");
    render(<MarginNotes items={[learned]} />);
    const link = screen.getByRole("link", {
      name: new RegExp(t("skills.learned.line", { name: "shop 註冊" })),
    });
    expect(link.getAttribute("href")).toBe("#/manage/skills/12");
  });
});

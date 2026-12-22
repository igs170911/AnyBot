import { act, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { fakeApi, reply } from "../lib/fakeApi.testutil";
import { currentToasts, resetToasts } from "./toastStore";
import {
  deleteBot,
  deleteFlow,
  deleteNote,
  deleteService,
  deleteSkill,
  deleteThread,
} from "./undoDelete";

afterEach(() => {
  resetToasts();
  vi.unstubAllGlobals();
});

const undo = () => act(async () => currentToasts()[0]?.undo?.());

// INV-undo-1: whatever is deleted without asking can be taken back
describe("undoDelete", () => {
  it.each([
    ["bot", deleteBot, "DELETE /bots/:id", "POST /bots/:id/restore"],
    ["flow", deleteFlow, "DELETE /flows/:id", "POST /flows/:id/restore"],
    ["note", deleteNote, "POST /memory/:id/delete", "POST /memory/:id/restore"],
    ["skill", deleteSkill, "DELETE /skills/:id", "POST /skills/:id/undelete"],
    [
      "thread",
      deleteThread,
      "DELETE /threads/:id",
      "POST /threads/:id/restore",
    ],
    [
      "service",
      deleteService,
      "DELETE /providers/:id",
      "POST /providers/:id/restore",
    ],
  ] as const)("a_%s_goes_at_once_and_comes_back", async (_, del, out, back) => {
    const api = fakeApi({ [out]: { ok: true }, [back]: { ok: true } });
    const after = { gone: vi.fn(), back: vi.fn() };
    await del({ id: 5, name: "Ann", title: "Ann" }, after);
    expect(api.called(out)).toHaveLength(1);
    expect(after.gone).toHaveBeenCalledTimes(1);
    expect(currentToasts()[0]?.text).toBe(
      t("ui.toast.deleted", { name: "Ann" }),
    );
    await undo();
    expect(api.called(back)).toHaveLength(1);
    expect(after.back).toHaveBeenCalledTimes(1);
  });

  it("a_refused_delete_says_why_changes_nothing_and_can_be_tried_again", async () => {
    let ok = false;
    fakeApi({
      "DELETE /threads/:id": () =>
        ok ? { ok: true } : reply(500, { error: "boom" }),
    });
    const gone = vi.fn();
    await deleteThread({ id: 5, title: "Ann" }, { gone });
    expect(currentToasts()[0]?.kind).toBe("error");
    expect(currentToasts()[0]?.text).toContain("Ann");
    expect(gone).not.toHaveBeenCalled();
    ok = true;
    act(() => currentToasts()[0]?.retry?.());
    await waitFor(() => expect(gone).toHaveBeenCalledTimes(1));
    expect(currentToasts()[0]?.undo).toBeTruthy();
  });

  it("a_failed_undo_says_so_and_can_be_tried_again", async () => {
    let ok = false;
    fakeApi({
      "POST /memory/:id/delete": { ok: true },
      "POST /memory/:id/restore": () =>
        ok ? { ok: true } : reply(500, { error: "x" }),
    });
    const back = vi.fn();
    await deleteNote({ id: 5, title: "Ann" }, { back });
    await undo();
    expect(currentToasts()[0]?.kind).toBe("error");
    expect(back).not.toHaveBeenCalled();
    ok = true;
    act(() => currentToasts()[0]?.retry?.());
    await waitFor(() => expect(back).toHaveBeenCalledTimes(1));
  });
});

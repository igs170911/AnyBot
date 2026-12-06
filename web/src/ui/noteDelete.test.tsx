import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { fakeApi, reply } from "../lib/fakeApi.testutil";
import { useNoteDelete } from "./noteDelete";
import { currentToasts, resetToasts } from "./toastStore";

afterEach(() => {
  cleanup();
  resetToasts();
});

function Host({ changed }: { changed: () => void }) {
  const del = useNoteDelete({ changed });
  return (
    <>
      <button type="button" onClick={() => del.ask({ id: 5, title: "Ann" })}>
        go
      </button>
      {del.dialog}
    </>
  );
}

describe("useNoteDelete", () => {
  it("asks_first_then_deletes_and_offers_to_take_it_back", async () => {
    const api = fakeApi({
      "POST /memory/:id/delete": { ok: true },
      "POST /memory/:id/restore": { ok: true },
    });
    const changed = vi.fn();
    render(<Host changed={changed} />);
    fireEvent.click(screen.getByText("go"));
    expect(screen.getByText(t("memory.deleteBody"))).toBeTruthy();
    // nothing is deleted until the person says yes
    expect(api.called("POST /memory/:id/delete")).toHaveLength(0);
    fireEvent.click(screen.getByRole("button", { name: t("memory.delete") }));
    await waitFor(() => expect(changed).toHaveBeenCalledTimes(1));
    const toast = currentToasts()[0];
    expect(toast?.text).toBe(t("memory.deleted", { title: "Ann" }));
    act(() => toast?.undo?.());
    await waitFor(() => expect(changed).toHaveBeenCalledTimes(2));
    expect(api.called("POST /memory/:id/restore")[0].path).toBe(
      "/memory/5/restore",
    );
  });

  it("a_refused_delete_says_why_and_changes_nothing", async () => {
    fakeApi({ "POST /memory/:id/delete": reply(500, { error: "boom" }) });
    const changed = vi.fn();
    render(<Host changed={changed} />);
    fireEvent.click(screen.getByText("go"));
    fireEvent.click(screen.getByRole("button", { name: t("memory.delete") }));
    await waitFor(() => expect(currentToasts()[0]?.kind).toBe("error"));
    expect(changed).not.toHaveBeenCalled();
  });

  it("a_failed_restore_says_so", async () => {
    fakeApi({
      "POST /memory/:id/delete": { ok: true },
      "POST /memory/:id/restore": reply(500, { error: "x" }),
    });
    render(<Host changed={() => {}} />);
    fireEvent.click(screen.getByText("go"));
    fireEvent.click(screen.getByRole("button", { name: t("memory.delete") }));
    await waitFor(() => expect(currentToasts()[0]?.undo).toBeTruthy());
    act(() => currentToasts()[0]?.undo?.());
    await waitFor(() =>
      expect(currentToasts()[0]?.text).toContain(t("memory.restoreFailed")),
    );
  });
});

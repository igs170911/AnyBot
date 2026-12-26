import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import type { ChangedFile } from "../../../lib/api/changes";
import { push } from "../../../lib/chatKit.testutil";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { currentToasts, resetToasts } from "../../../ui/toastStore";
import { ChangesButton } from "./ChangesButton";
import { ChangesDrawer } from "./ChangesDrawer";
import { setNotes } from "./notes";
import { closeChanges, openChanges } from "./openStore";

vi.mock("../../../lib/eventStream", async (orig) =>
  (await import("../../../lib/chatKit.testutil")).streamMock(await orig()),
);

const file = (over: Partial<ChangedFile> = {}): ChangedFile => ({
  path: "src/add.mjs",
  was: null,
  how: "changed",
  added: 1,
  removed: 1,
  patch: "@@ -1 +1 @@\n-a - b\n+a + b\n",
  ...over,
});

beforeEach(() => setNotes(1, []));
afterEach(() => {
  act(closeChanges);
  cleanup();
  vi.unstubAllGlobals();
});

const ROUTE = "GET /threads/:id/changes";
const draw = (send = vi.fn()) => {
  render(<ChangesDrawer threadId={1} send={send} />);
  act(openChanges);
  return send;
};
const on = (line: string) =>
  screen.getByRole("button", { name: t("changes.noteOn", { line }) });

describe("ChangesButton", () => {
  it("counts the lines, and is not there while nothing changed", async () => {
    const api = fakeApi({ [ROUTE]: { files: [], more: 0 } });
    render(<ChangesButton threadId={1} />);
    await waitFor(() => expect(api.called(ROUTE)).toHaveLength(1));
    expect(screen.queryByRole("button")).toBeNull();
    api.on(ROUTE, { files: [file({ added: 12, removed: 3 })], more: 0 });
    act(() => push("project.kept", { at: "end", tree: "x" }));
    const button = await screen.findByRole("button");
    expect(button.textContent).toBe("+12 −3");
  });

  it("a conversation no turn has worked in has none; another failure does", async () => {
    const api = fakeApi({
      [ROUTE]: () => reply(409, { error: "x", code: "project_not_kept" }),
    });
    render(<ChangesButton threadId={1} />);
    await waitFor(() => expect(api.called(ROUTE)).toHaveLength(1));
    expect(screen.queryByRole("button")).toBeNull();
    api.on(ROUTE, () => reply(409, { error: "x", code: "project_too_big" }));
    act(() => push("project.restored", {}));
    expect(await screen.findByLabelText(t("changes.openPlain"))).toBeTruthy();
  });
});

describe("ChangesDrawer", () => {
  it("notes on lines go to the Bot as one message", async () => {
    fakeApi({ [ROUTE]: { files: [file()], more: 2 } });
    const send = draw();
    await screen.findByText(t("changes.more", { n: 2 }));
    fireEvent.click(on("src/add.mjs:1"));
    const box = screen.getByLabelText(
      t("changes.noteLabel", { line: "src/add.mjs:1" }),
    );
    expect(document.activeElement).toBe(box);
    fireEvent.change(box, { target: { value: "加上型別" } });
    fireEvent.click(screen.getByRole("button", { name: t("changes.save") }));
    expect(screen.getByText("加上型別")).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: t("changes.send", { n: 1 }) }),
    );
    expect(send).toHaveBeenCalledWith(
      `${t("changes.ask")}\n\n1. src/add.mjs:1\n> a + b\n加上型別`,
    );
    expect(screen.queryByText("加上型別")).toBeNull();
  });

  it("Escape leaves the note, not the drawer", async () => {
    fakeApi({ [ROUTE]: { files: [file()], more: 0 } });
    draw();
    await screen.findByText("src/add.mjs");
    const gone = t("changes.goneLine", { path: "src/add.mjs", no: 1 });
    fireEvent.click(on(gone));
    fireEvent.keyDown(
      screen.getByLabelText(t("changes.noteLabel", { line: gone })),
      { key: "Escape" },
    );
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.getByText("src/add.mjs")).toBeTruthy();
  });

  it("a note whose line changed since is kept, and says where it was", async () => {
    setNotes(1, [
      { path: "src/add.mjs", gone: false, no: 1, code: "a * b", text: "不對" },
    ]);
    fakeApi({ [ROUTE]: { files: [file()], more: 0 } });
    draw();
    await screen.findByText(t("changes.moved"));
    expect(screen.getByText("src/add.mjs:1")).toBeTruthy();
    fireEvent.click(screen.getByLabelText(t("changes.remove")));
    expect(screen.queryByText("不對")).toBeNull();
  });

  it("shows the last turn alone, and reads again while the Bot works", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const api = fakeApi({
        [ROUTE]: (_: unknown, __: unknown, url: URL) =>
          url.search ? { files: [], more: 0 } : { files: [file()], more: 0 },
      });
      draw();
      await screen.findByText("src/add.mjs");
      act(() => push("tool.finished", {}));
      act(() => push("tool.finished", {}));
      await act(() => vi.advanceTimersByTimeAsync(1000));
      expect(api.called(ROUTE)).toHaveLength(2);
      fireEvent.click(screen.getByLabelText(t("changes.turn")));
      await screen.findByText(t("changes.noneTurn"));
    } finally {
      vi.useRealTimers();
    }
  });

  it("says when a file cannot be shown, and closes a long one", async () => {
    fakeApi({
      [ROUTE]: {
        files: [
          file({ path: "a.png", how: "added", patch: null }),
          file({ path: "b.txt", was: "c.txt", how: "renamed", added: 900 }),
        ],
        more: 0,
      },
    });
    draw();
    await screen.findByText(t("changes.noText"));
    expect(screen.getByText(t("changes.added"))).toBeTruthy();
    expect(
      screen.getByText(t("changes.renamed", { was: "c.txt" })),
    ).toBeTruthy();
    const long = screen.getByRole("button", { name: /b\.txt/ });
    expect(long.getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(long);
    expect(on("b.txt:1")).toBeTruthy();
  });

  const REVIEW = "GET /threads/:id/review";
  const DROP = "DELETE /threads/:id/review/:seq";
  const mark = (seq: number, over = {}) => ({
    seq,
    path: "src/add.mjs",
    gone: false,
    no: 1,
    code: "a + b",
    text: `wrong ${seq}`,
    ...over,
  });

  it("shows what a review found on its line, as it comes; one that is put away stays away", async () => {
    const api = fakeApi({
      [ROUTE]: { files: [file()], more: 0 },
      [REVIEW]: [],
      [DROP]: () => reply(204),
    });
    draw();
    await waitFor(() => expect(api.called(REVIEW)).toHaveLength(1));
    // the line of the last one reads differently by now
    api.on(REVIEW, [mark(5), mark(6, { code: "a * b" })]);
    act(() => push("review.mark", {}));
    await screen.findByText("wrong 5");
    expect(screen.queryByText("wrong 6")).toBeNull();
    expect(screen.getByText(t("changes.foundSum", { n: 1 }))).toBeTruthy();
    fireEvent.click(screen.getByText(t("changes.markDrop")));
    expect(screen.queryByText("wrong 5")).toBeNull();
    await waitFor(() => expect(api.called(DROP)).toHaveLength(1));
    expect(screen.queryByText(t("changes.count", { n: 1 }))).toBeNull();
  });

  it("what is to be fixed joins the person's own notes and goes to the Bot with them", async () => {
    const api = fakeApi({
      [ROUTE]: { files: [file()], more: 0 },
      [REVIEW]: [mark(5), mark(6, { gone: true, code: "a - b" })],
      [DROP]: () => reply(204),
    });
    setNotes(1, [
      { path: "src/add.mjs", gone: false, no: 1, code: "a + b", text: "mine" },
    ]);
    const send = draw();
    fireEvent.click(await screen.findByText(t("changes.fixAll")));
    expect(screen.queryByText(t("changes.fixAll"))).toBeNull();
    await waitFor(() => expect(api.called(DROP)).toHaveLength(2));
    fireEvent.click(screen.getByText(t("changes.send", { n: 2 })));
    const said = send.mock.calls[0]?.[0] as string;
    expect(said).toContain("mine\nwrong 5");
    expect(said).toContain("wrong 6");
  });

  it("says so when a mark could not be put away, and shows it again", async () => {
    fakeApi({
      [ROUTE]: { files: [file()], more: 0 },
      [REVIEW]: [mark(5)],
      [DROP]: () => reply(500, { error: "disk" }),
    });
    draw();
    fireEvent.click(await screen.findByText(t("changes.markDrop")));
    await waitFor(() => expect(currentToasts()).toHaveLength(1));
    expect(await screen.findByText("wrong 5")).toBeTruthy();
    resetToasts();
  });
});

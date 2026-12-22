import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { emit } from "../../lib/events.testutil";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { closeThreadFiles, openThreadFiles } from "../../lib/threadFilesStore";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);
vi.mock("../../ui/files/FilePreview", () => ({
  FilePreview: (p: { file: { name: string }; onClose: () => void }) => (
    <div role="dialog" aria-label="preview">
      {p.file.name}
      <button type="button" onClick={p.onClose}>
        close preview
      </button>
    </div>
  ),
}));

import { ThreadFilesDrawer } from "./ThreadFilesDrawer";

const B = bot(1, { name: "Alpha" });
const f = (id: string) => ({
  id,
  name: `${id}.txt`,
  bytes: 10,
  mime: "text/plain",
  kind: "doc",
  dir: "in",
  bot_id: 1,
  thread_id: 5,
  machine: "host",
  created_ms: 1,
  sha12: "x",
  viewed: false,
});

beforeEach(() => {
  window.location.hash = "#/chat/1/5";
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
});
afterEach(() => {
  cleanup();
  closeThreadFiles();
  vi.unstubAllGlobals();
});

describe("ThreadFilesDrawer", () => {
  it("files that cannot be read are said, with retry", async () => {
    const api = fakeApi({ "GET /files": () => reply(500, {}) });
    render(<ThreadFilesDrawer bot={B} threadId={5} />);
    act(() => openThreadFiles());
    await screen.findByText(t("tasks.loadFailed"));
    api.on("GET /files", { files: [f("a")], next: null });
    fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
    await screen.findByText("a.txt");
  });

  // FR-out-11
  it("renders nothing until opened, then lists this conversation's files", async () => {
    const api = fakeApi({ "GET /files": { files: [f("a")], next: null } });
    render(<ThreadFilesDrawer bot={B} threadId={5} />);
    expect(screen.queryByRole("dialog")).toBeNull();
    act(() => openThreadFiles());
    expect(await screen.findByText("a.txt")).toBeTruthy();
    expect(api.called("GET /files")[0].url.searchParams.get("thread")).toBe(
      "5",
    );
  });

  it("says when the conversation has no files", async () => {
    fakeApi({ "GET /files": { files: [], next: null } });
    render(<ThreadFilesDrawer bot={B} threadId={5} />);
    act(() => openThreadFiles());
    expect(await screen.findByText(t("outputs.thread.empty"))).toBeTruthy();
  });

  it("closes with the X, the scrim and Escape", async () => {
    fakeApi({ "GET /files": { files: [], next: null } });
    render(<ThreadFilesDrawer bot={B} threadId={5} />);
    for (const how of ["x", "scrim", "esc"]) {
      act(() => openThreadFiles());
      await screen.findByRole("dialog");
      if (how === "x")
        fireEvent.click(
          screen.getAllByRole("button", { name: t("common.close") })[1],
        );
      if (how === "scrim")
        fireEvent.click(
          screen.getAllByRole("button", { name: t("common.close") })[0],
        );
      if (how === "esc") fireEvent.keyDown(document, { key: "Escape" });
      expect(screen.queryByRole("dialog")).toBeNull();
    }
  });

  it("'all files' closes the drawer and goes to the 檔案 page", async () => {
    fakeApi({ "GET /files": { files: [], next: null } });
    render(<ThreadFilesDrawer bot={B} threadId={5} />);
    act(() => openThreadFiles());
    fireEvent.click(
      await screen.findByRole("button", { name: t("outputs.thread.all") }),
    );
    expect(window.location.hash).toBe("#/outputs");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("a finished tool in this thread refreshes the list; one in another thread does not", async () => {
    const api = fakeApi({ "GET /files": { files: [f("a")], next: null } });
    render(<ThreadFilesDrawer bot={B} threadId={5} />);
    act(() => openThreadFiles());
    await screen.findByText("a.txt");
    act(() => emit("tool.finished", { thread_id: 99 }));
    expect(api.called("GET /files")).toHaveLength(1);
    act(() => emit("tool.finished", { thread_id: 5 }));
    await waitFor(() => expect(api.called("GET /files")).toHaveLength(2));
  });

  it("clicking a file opens the preview on top of the drawer", async () => {
    fakeApi({ "GET /files": { files: [f("a")], next: null } });
    render(<ThreadFilesDrawer bot={B} threadId={5} />);
    act(() => openThreadFiles());
    fireEvent.click(await screen.findByRole("button", { name: "a.txt" }));
    expect(await screen.findByRole("dialog", { name: "preview" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "close preview" }));
    expect(screen.queryByRole("dialog", { name: "preview" })).toBeNull();
  });
});

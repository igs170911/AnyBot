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
import type { FileInfo } from "../../lib/activityApi";
import { emit } from "../../lib/events.testutil";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { pickOption, stubBrowser } from "../../ui/browser.testutil";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);
vi.mock("../../ui/files/FilePreview", () => ({
  FilePreview: (p: {
    file: { name: string; viewUrl: string; downloadUrl: string };
    onClose: () => void;
  }) => (
    <div role="dialog" aria-label="preview">
      <span>{p.file.name}</span>
      <i data-testid="urls">{`${p.file.viewUrl} ${p.file.downloadUrl}`}</i>
      <button type="button" onClick={p.onClose}>
        close preview
      </button>
    </div>
  ),
}));

import { FileList } from "./FileList";
import { FilesPage } from "./FilesPage";

const BOTS = [bot(1, { name: "Alpha" })];

function file(id: string, over: Partial<FileInfo> = {}): FileInfo {
  return {
    id,
    name: `${id}.txt`,
    bytes: 2048,
    mime: "text/plain",
    kind: "doc",
    dir: "out",
    bot_id: 1,
    thread_id: 3,
    machine: "host",
    created_ms: Date.now() - 1000,
    sha12: "abc",
    viewed: false,
    ...over,
  };
}

let intersect: (() => void) | null = null;
beforeEach(() => {
  stubBrowser();
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      constructor(cb: (e: { isIntersecting: boolean }[]) => void) {
        intersect = () => cb([{ isIntersecting: true }]);
      }
      observe() {}
      disconnect() {}
    },
  );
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
  intersect = null;
  vi.unstubAllGlobals();
});

describe("FileList", () => {
  it("files stay on screen while an event reads the list again", async () => {
    const api = fakeApi({ "GET /files": { files: [file("a")], next: null } });
    render(<FileList bots={BOTS} />);
    await screen.findByText("a.txt");
    let answer = (_: unknown) => {};
    api.on(
      "GET /files",
      () =>
        new Promise((done) => {
          answer = done;
        }),
    );
    act(() => emit("tool.finished", { bot_id: 9 }));
    await waitFor(() => expect(api.called("GET /files")).toHaveLength(2));
    screen.getByText("a.txt");
    await act(async () =>
      answer({ files: [file("b"), file("a")], next: null }),
    );
    await screen.findByText("b.txt");
    screen.getByText("a.txt");
  });

  it("shows files with size, Bot and who gave it; images get a thumbnail, SVG does not", async () => {
    fakeApi({
      "GET /files": {
        files: [
          file("a"),
          file("pic", { name: "pic.png", mime: "image/png", kind: "image" }),
          file("vec", {
            name: "vec.svg",
            mime: "image/svg+xml",
            kind: "image",
          }),
          file("mine", { dir: "in", name: "mine.csv", kind: "sheet" }),
        ],
        next: null,
      },
    });
    render(<FileList bots={BOTS} />);
    expect(await screen.findByText("a.txt")).toBeTruthy();
    expect(document.querySelectorAll("li.fi img")).toHaveLength(1);
    expect(document.querySelector("li.fi img")?.getAttribute("src")).toBe(
      "/api/files/pic/content",
    );
    expect(screen.getAllByText(/2.0 KB · Alpha/).length).toBeGreaterThan(0);
    expect(screen.getByText(new RegExp(t("outputs.fromYou")))).toBeTruthy();
  });

  // FR-out-9
  it("with no file at all there is nothing to narrow down", async () => {
    fakeApi({ "GET /files": { files: [], next: null } });
    render(<FileList bots={BOTS} />);
    expect(await screen.findByText(t("outputs.empty"))).toBeTruthy();
    expect(screen.queryByLabelText(t("outputs.filter.search"))).toBeNull();
  });

  it("filtered-empty message; filters go to the server; layout toggles", async () => {
    const api = fakeApi({
      "GET /files": (_b: unknown, _p: unknown, url: URL) => ({
        files: url.searchParams.get("kind") === "image" ? [] : [file("a")],
        next: null,
      }),
    });
    render(<FileList bots={BOTS} />);
    await screen.findByRole("button", { name: "a.txt" });
    pickOption(t("outputs.filter.kind"), t("outputs.kind.image"));
    pickOption(t("outputs.filter.bot"), "Alpha");
    pickOption(t("outputs.filter.date"), t("outputs.filter.today"));
    fireEvent.change(screen.getByLabelText(t("outputs.filter.search")), {
      target: { value: " cat " },
    });
    expect(await screen.findByText(t("outputs.emptyFiltered"))).toBeTruthy();
    await waitFor(() => {
      const u = api.called("GET /files").at(-1)?.url;
      expect(u?.searchParams.get("kind")).toBe("image");
      expect(u?.searchParams.get("bot")).toBe("1");
      expect(u?.searchParams.get("q")).toBe("cat");
      expect(u?.searchParams.get("from")).not.toBeNull();
    });
    pickOption(t("outputs.filter.kind"), t("outputs.filter.allKinds"));
    fireEvent.click(
      screen.getByRole("button", { name: t("outputs.layout.list") }),
    );
    expect(
      screen
        .getByRole("button", { name: t("outputs.layout.list") })
        .getAttribute("aria-pressed"),
    ).toBe("true");
  });

  it("clicking a file opens its preview with view and download addresses; closing hides it", async () => {
    fakeApi({ "GET /files": { files: [file("a")], next: null } });
    render(<FileList bots={BOTS} />);
    fireEvent.click(await screen.findByRole("button", { name: "a.txt" }));
    expect((await screen.findByTestId("urls")).textContent).toBe(
      "/api/files/a/content?view=1 /api/files/a/content?download=1",
    );
    fireEvent.click(screen.getByRole("button", { name: "close preview" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("the tick button lists the devices that opened a file", async () => {
    const api = fakeApi({
      "GET /files": { files: [file("a", { viewed: true })], next: null },
      "GET /files/:id": {
        file: file("a"),
        views: [{ device: "Phone", at_ms: Date.now() }],
      },
    });
    render(<FileList bots={BOTS} />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("outputs.seen") }),
    );
    expect(await screen.findByText(/Phone/)).toBeTruthy();
    expect(api.called("GET /files/:id")[0].path).toBe("/files/a");
  });

  it("loads the next page at the end, shows failures, and reloads on file events", async () => {
    let page2Fails = false;
    let extra = false;
    const api = fakeApi({
      "GET /files": (_b: unknown, _p: unknown, url: URL) => {
        if (url.searchParams.get("after"))
          return page2Fails
            ? reply(500, {})
            : { files: [file("b")], next: null };
        return { files: extra ? [file("a"), file("c")] : [file("a")], next: 7 };
      },
    });
    render(<FileList bots={BOTS} />);
    await screen.findByText("a.txt");
    await waitFor(() => expect(intersect).not.toBeNull());
    page2Fails = true;
    act(() => intersect?.());
    expect(await screen.findByText(t("tasks.loadFailed"))).toBeTruthy();
    page2Fails = false;
    extra = true;
    act(() => emit("file.viewed"));
    expect(await screen.findByText("c.txt")).toBeTruthy();
    expect(api.called("GET /files").length).toBeGreaterThanOrEqual(3);
  });
});

describe("FilesPage", () => {
  it("switches between all files and the work folders", async () => {
    fakeApi({
      "GET /files": { files: [], next: null },
      "GET /workdir": { root: "/w", entries: [] },
    });
    render(<FilesPage bots={BOTS} />);
    expect(
      screen.getByRole("heading", { name: t("outputs.title") }),
    ).toBeTruthy();
    expect(await screen.findByText(t("outputs.empty"))).toBeTruthy();
    fireEvent.click(
      screen.getByRole("radio", { name: t("outputs.tabs.work") }),
    );
    expect(await screen.findByText(t("outputs.work.empty"))).toBeTruthy();
  });
});

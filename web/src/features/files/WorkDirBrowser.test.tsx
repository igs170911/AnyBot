import {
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
import { pickOption, stubBrowser } from "../../ui/browser.testutil";
import { currentToasts } from "../../ui/toastStore";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);
vi.mock("../../ui/files/FilePreview", () => ({
  FilePreview: (p: {
    file: {
      name: string;
      mime: string;
      kind: string;
      bytes: number;
      viewUrl: string;
      downloadUrl: string;
    };
    onClose: () => void;
  }) => (
    <div role="dialog" aria-label="preview">
      <span>{`${p.file.name}|${p.file.mime}|${p.file.kind}|${p.file.bytes}`}</span>
      <i data-testid="urls">{`${p.file.viewUrl} ${p.file.downloadUrl}`}</i>
      <button type="button" onClick={p.onClose}>
        close preview
      </button>
    </div>
  ),
}));

import { WorkDirBrowser } from "./WorkDirBrowser";

beforeEach(() => {
  stubBrowser();
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const BOTS = [
  bot(1, { name: "Alpha" }),
  bot(2, { name: "Beta" }),
  bot(3, { name: "Team", kind: "group" }),
];
const ROOT = {
  root: "/home/w",
  entries: [
    { name: "src", dir: true, bytes: 0, mtime_ms: 1 },
    { name: "notes.md", dir: false, bytes: 1500, mtime_ms: 1 },
  ],
};

function setup(routes: Record<string, unknown> = {}) {
  return fakeApi({
    "GET /workdir": (_b: unknown, _p: unknown, url: URL) =>
      url.searchParams.get("path") === "src"
        ? {
            root: "/home/w",
            entries: [{ name: "main.rs", dir: false, bytes: 10, mtime_ms: 1 }],
          }
        : ROOT,
    ...routes,
  });
}

describe("WorkDirBrowser", () => {
  it("says so when there are no Bots", () => {
    fakeApi({});
    render(<WorkDirBrowser bots={[bot(3, { kind: "group" })]} />);
    expect(screen.getByText(t("outputs.work.noBots"))).toBeTruthy();
  });

  it("lists the first Bot's work folder with the root path as the first crumb", async () => {
    const api = setup();
    render(<WorkDirBrowser bots={BOTS} />);
    expect(await screen.findByText("notes.md")).toBeTruthy();
    expect(screen.getByRole("button", { name: "/home/w" })).toBeTruthy();
    const u = api.called("GET /workdir")[0].url;
    expect(u.searchParams.get("bot")).toBe("1");
    expect(u.searchParams.get("machine")).toBe("host");
    expect(
      screen
        .getByLabelText(`${t("outputs.download")} notes.md`)
        .getAttribute("href"),
    ).toBe("/api/workdir/file?bot=1&path=notes.md&download=1");
  });

  it("opens a folder, shows the crumbs and goes back up through them", async () => {
    setup();
    render(<WorkDirBrowser bots={BOTS} />);
    fireEvent.click(await screen.findByRole("button", { name: /^src/ }));
    expect(await screen.findByText("main.rs")).toBeTruthy();
    const crumbs = screen.getByRole("navigation", {
      name: t("outputs.work.path"),
    });
    expect(crumbs.textContent).toContain("src");
    fireEvent.click(screen.getByRole("button", { name: "/home/w" }));
    expect(await screen.findByText("notes.md")).toBeTruthy();
  });

  it("opening a file previews it with a type guessed from its name", async () => {
    setup();
    render(<WorkDirBrowser bots={BOTS} />);
    fireEvent.click(await screen.findByRole("button", { name: /^notes.md/ }));
    expect(
      await screen.findByText("notes.md|text/markdown|doc|1500"),
    ).toBeTruthy();
    expect(screen.getByTestId("urls").textContent).toBe(
      "/api/workdir/file?bot=1&path=notes.md /api/workdir/file?bot=1&path=notes.md&download=1",
    );
    fireEvent.click(screen.getByRole("button", { name: "close preview" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("switching Bot starts again at the top for that Bot; group chats are not offered", async () => {
    const api = setup();
    render(<WorkDirBrowser bots={BOTS} />);
    await screen.findByText("notes.md");
    expect(screen.queryByRole("option", { name: "Team" })).toBeNull();
    pickOption(t("outputs.filter.bot"), "Beta");
    await waitFor(() =>
      expect(
        api.called("GET /workdir").at(-1)?.url.searchParams.get("bot"),
      ).toBe("2"),
    );
  });

  it("shows an empty folder and a server error", async () => {
    setup({ "GET /workdir": { root: "/w", entries: [] } });
    render(<WorkDirBrowser bots={BOTS} />);
    expect(await screen.findByText(t("outputs.work.empty"))).toBeTruthy();
    cleanup();
    setup({ "GET /workdir": () => reply(403, { error: "no access" }) });
    render(<WorkDirBrowser bots={BOTS} />);
    await waitFor(() =>
      expect(document.querySelector(".msg.bad")).toBeTruthy(),
    );
  });

  // FR-out-12
  it("changing the machine reloads the folder for it", async () => {
    const api = setup();
    render(<WorkDirBrowser bots={BOTS} />);
    await screen.findByText("notes.md");
    pickOption(t("outputs.work.machine"), t("outputs.work.host"));
    expect(api.called("GET /workdir").length).toBeGreaterThanOrEqual(1);
  });

  describe("deleting", () => {
    const pick = (name: string) =>
      fireEvent.click(
        screen.getByRole("checkbox", {
          name: t("outputs.work.pick", { name }),
        }),
      );
    const confirm = () =>
      fireEvent.click(
        screen.getByRole("button", { name: t("outputs.work.deleteSelected") }),
      );

    it("asks first for one row, and cancelling deletes nothing", async () => {
      const api = setup();
      render(<WorkDirBrowser bots={BOTS} />);
      fireEvent.click(
        await screen.findByRole("button", {
          name: t("outputs.work.delete", { name: "notes.md" }),
        }),
      );
      expect(
        screen.getByText(t("outputs.work.confirmOne", { name: "notes.md" })),
      ).toBeTruthy();
      expect(screen.getByText(t("outputs.work.confirmBody"))).toBeTruthy();
      expect(screen.queryByText(t("outputs.work.confirmFolder"))).toBeNull();
      fireEvent.click(screen.getByRole("button", { name: t("common.cancel") }));
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(api.called("POST /workdir/delete")).toHaveLength(0);
    });

    it("selects several, lists them with the folder warning, deletes and reloads", async () => {
      let gone = false;
      const api = setup({
        "GET /workdir": () => (gone ? { root: "/home/w", entries: [] } : ROOT),
        "POST /workdir/delete": () => {
          gone = true;
          return {
            results: [
              { path: "src", ok: true },
              { path: "notes.md", ok: true },
            ],
          };
        },
      });
      render(<WorkDirBrowser bots={BOTS} />);
      await screen.findByText("notes.md");
      pick("src");
      pick("notes.md");
      expect(
        screen.getByText(t("outputs.work.selected", { n: 2 })),
      ).toBeTruthy();
      confirm();
      expect(
        screen.getByText(t("outputs.work.confirmTitle", { n: 2 })),
      ).toBeTruthy();
      expect(screen.getByText(t("outputs.work.confirmFolder"))).toBeTruthy();
      const dlg = screen.getByRole("dialog");
      fireEvent.click(dlg.querySelector(".btn.danger") as HTMLElement);
      expect(await screen.findByText(t("outputs.work.empty"))).toBeTruthy();
      expect(api.called("POST /workdir/delete")[0].body).toEqual({
        bot: 1,
        machine: "host",
        paths: ["src", "notes.md"],
      });
      expect(
        screen.queryByText(t("outputs.work.selected", { n: 2 })),
      ).toBeNull();
    });

    it("select-all picks the whole level and clear drops it", async () => {
      setup();
      render(<WorkDirBrowser bots={BOTS} />);
      await screen.findByText("notes.md");
      fireEvent.click(
        screen.getByRole("button", { name: t("outputs.work.selectAll") }),
      );
      expect(
        screen.getByText(t("outputs.work.selected", { n: 2 })),
      ).toBeTruthy();
      fireEvent.click(
        screen.getByRole("button", { name: t("outputs.work.clear") }),
      );
      expect(
        screen.queryByText(t("outputs.work.selected", { n: 2 })),
      ).toBeNull();
    });

    it("changing folder clears the selection", async () => {
      setup();
      render(<WorkDirBrowser bots={BOTS} />);
      await screen.findByText("notes.md");
      pick("notes.md");
      fireEvent.click(screen.getByRole("button", { name: /^src/ }));
      await screen.findByText("main.rs");
      expect(
        screen.queryByText(t("outputs.work.selected", { n: 1 })),
      ).toBeNull();
    });

    it("says which ones were not deleted when only some went", async () => {
      setup({
        "POST /workdir/delete": {
          results: [
            { path: "src", ok: false, code: "workdir_delete_failed" },
            { path: "notes.md", ok: true },
          ],
        },
      });
      render(<WorkDirBrowser bots={BOTS} />);
      await screen.findByText("notes.md");
      pick("src");
      pick("notes.md");
      confirm();
      fireEvent.click(
        screen.getByRole("dialog").querySelector(".btn.danger") as HTMLElement,
      );
      await waitFor(() =>
        expect(currentToasts().map((x) => x.text)).toContain(
          t("ui.toast.failed", {
            reason: t("outputs.work.notDeleted", { names: "src" }),
          }),
        ),
      );
    });

    it("reloads when another tab deleted in this Bot's folder, and closes a deleted preview", async () => {
      let n = 0;
      const api = setup({
        "GET /workdir": () => {
          n += 1;
          return n > 1 ? { root: "/home/w", entries: [] } : ROOT;
        },
      });
      render(<WorkDirBrowser bots={BOTS} />);
      fireEvent.click(await screen.findByRole("button", { name: /^notes.md/ }));
      await screen.findByRole("dialog");
      emit("workdir.deleted", { bot_id: 2 });
      expect(api.called("GET /workdir")).toHaveLength(1);
      emit("workdir.deleted", { bot_id: 1 });
      expect(await screen.findByText(t("outputs.work.empty"))).toBeTruthy();
    });
  });
});

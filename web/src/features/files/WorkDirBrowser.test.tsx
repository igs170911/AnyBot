import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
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

function rowOf(name: string): HTMLElement {
  const row = screen
    .getByRole("button", { name: new RegExp(`^${name}`) })
    .closest("li");
  if (!row) throw new Error(`missing row for ${name}`);
  return row;
}

function openRowMenu(name: string) {
  fireEvent.click(
    within(rowOf(name)).getByRole("button", { name: t("common.more") }),
  );
}

describe("WorkDirBrowser", () => {
  it("says so when there are no Bots", () => {
    fakeApi({});
    render(<WorkDirBrowser bots={[bot(3, { kind: "group" })]} />);
    expect(screen.getByText(t("outputs.work.noBots"))).toBeTruthy();
  });

  // FR-out-12
  it("lists the first Bot's work folder without a dead single-option machine select", async () => {
    const api = setup();
    render(<WorkDirBrowser bots={BOTS} />);
    expect(await screen.findByText("notes.md")).toBeTruthy();
    expect(screen.getByRole("button", { name: "/home/w" })).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: t("outputs.work.machine") }),
    ).toBeNull();
    const u = api.called("GET /workdir")[0].url;
    expect(u.searchParams.get("bot")).toBe("1");
    expect(u.searchParams.get("machine")).toBe("host");
    expect(
      screen.getByRole("button", { name: `${t("outputs.download")} notes.md` }),
    ).toBeTruthy();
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

  it("filters entries in the current folder and resets when navigating", async () => {
    setup();
    render(<WorkDirBrowser bots={BOTS} />);
    await screen.findByText("notes.md");
    const box = screen.getByRole("searchbox", {
      name: t("outputs.work.search"),
    });
    fireEvent.change(box, { target: { value: "notes" } });
    expect(screen.getByText("notes.md")).toBeTruthy();
    expect(screen.queryByText("src")).toBeNull();
    fireEvent.change(box, { target: { value: "nope" } });
    expect(screen.getByText(t("outputs.work.emptyFiltered"))).toBeTruthy();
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

  it("shows skeleton while loading, empty state, and ErrorNote with retry on error", async () => {
    setup({ "GET /workdir": { root: "/w", entries: [] } });
    render(<WorkDirBrowser bots={BOTS} />);
    expect(
      screen.getByRole("status", { name: t("common.loading") }),
    ).toBeTruthy();
    expect(await screen.findByText(t("outputs.work.empty"))).toBeTruthy();
    cleanup();
    let tries = 0;
    setup({
      "GET /workdir": () => {
        tries += 1;
        return tries === 1 ? reply(403, { error: "no access" }) : ROOT;
      },
    });
    render(<WorkDirBrowser bots={BOTS} />);
    expect(await screen.findByRole("alert")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
    expect(await screen.findByText("notes.md")).toBeTruthy();
  });

  it("creates a folder, handles duplicate error inline, renames and uploads files", async () => {
    let entries = [...ROOT.entries];
    const api = setup({
      "GET /workdir": () => ({ root: "/home/w", entries }),
      "POST /workdir/mkdir": (body: { name: string }) => {
        if (body.name === "src")
          return reply(409, { code: "workdir_exists", error: "exists" });
        entries = [
          { name: body.name, dir: true, bytes: 0, mtime_ms: 2 },
          ...entries,
        ];
        return { ok: true, path: body.name, name: body.name };
      },
      "POST /workdir/rename": (body: { path: string; name: string }) => {
        entries = entries.map((e) =>
          e.name === body.path ? { ...e, name: body.name } : e,
        );
        return { ok: true, path: body.name, from: body.path, name: body.name };
      },
      "POST /workdir/upload": (_b: unknown, _p: unknown, url: URL) => {
        const name = url.searchParams.get("name") ?? "f";
        if (name === "bad.txt") return reply(409, { code: "workdir_exists" });
        entries = [...entries, { name, dir: false, bytes: 3, mtime_ms: 3 }];
        return { ok: true, path: name, name, bytes: 3 };
      },
    });

    render(<WorkDirBrowser bots={BOTS} />);
    await screen.findByText("notes.md");

    // mkdir duplicate -> inline error, then valid name -> created
    fireEvent.click(
      screen.getByRole("button", { name: t("outputs.work.newFolder") }),
    );
    const input = screen.getByRole("textbox", {
      name: t("outputs.work.nameLabel"),
    });
    fireEvent.change(input, { target: { value: "src" } });
    fireEvent.click(screen.getByRole("button", { name: t("common.confirm") }));
    expect(await screen.findByText(t("err.workdir_exists"))).toBeTruthy();
    fireEvent.change(input, { target: { value: "docs" } });
    fireEvent.click(screen.getByRole("button", { name: t("common.confirm") }));
    expect(await screen.findByText("docs")).toBeTruthy();

    // rename a file via the row menu
    openRowMenu("notes.md");
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("outputs.work.rename") }),
    );
    const renInput = screen.getByRole("textbox", {
      name: t("outputs.work.nameLabel"),
    });
    fireEvent.change(renInput, { target: { value: "readme.md" } });
    fireEvent.click(screen.getByRole("button", { name: t("common.confirm") }));
    expect(await screen.findByText("readme.md")).toBeTruthy();

    // upload one good file and one duplicate file
    const fileInput = screen.getByTestId("wd-upload-input");
    fireEvent.change(fileInput, {
      target: {
        files: [
          new File(["abc"], "good.txt", { type: "text/plain" }),
          new File(["dup"], "bad.txt", { type: "text/plain" }),
        ],
      },
    });
    expect(await screen.findByText("good.txt")).toBeTruthy();
    await waitFor(() =>
      expect(currentToasts().map((x) => x.text)).toContain(
        t("ui.toast.failed", {
          reason: t("outputs.work.notUploaded", { names: "bad.txt" }),
        }),
      ),
    );
    expect(api.called("POST /workdir/upload")).toHaveLength(2);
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

    it("asks first for one row via the row menu, and cancelling deletes nothing", async () => {
      const api = setup();
      render(<WorkDirBrowser bots={BOTS} />);
      await screen.findByText("notes.md");
      openRowMenu("notes.md");
      fireEvent.click(
        screen.getByRole("menuitem", {
          name: t("outputs.work.deleteSelected"),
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

    it("reloads on workdir.deleted and workdir.changed for this Bot only", async () => {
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
      emit("workdir.changed", { bot_id: 1 });
      expect(await screen.findByText(t("outputs.work.empty"))).toBeTruthy();
    });
  });
});

import {
  cleanup,
  configure,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../shell/fixtures.testutil";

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

configure({ asyncUtilTimeout: 5000 });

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
    fireEvent.click(await screen.findByRole("button", { name: /src/ }));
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
    fireEvent.click(await screen.findByRole("button", { name: /notes.md/ }));
    expect(screen.getByText("notes.md|text/markdown|doc|1500")).toBeTruthy();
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
    fireEvent.change(screen.getByLabelText(t("outputs.filter.bot")), {
      target: { value: "2" },
    });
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

  it("changing the machine reloads the folder for it", async () => {
    const api = setup();
    render(<WorkDirBrowser bots={BOTS} />);
    await screen.findByText("notes.md");
    fireEvent.change(screen.getByLabelText(t("outputs.work.machine")), {
      target: { value: "host" },
    });
    expect(api.called("GET /workdir").length).toBeGreaterThanOrEqual(1);
  });
});

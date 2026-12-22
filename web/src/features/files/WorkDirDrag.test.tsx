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
import { type FakeApi, fakeApi } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { pickOption, stubBrowser } from "../../ui/browser.testutil";
import { currentToasts, resetToasts } from "../../ui/toastStore";
import { WorkDirBrowser } from "./WorkDirBrowser";

const BOTS = [bot(1, { name: "Alpha" }), bot(2, { name: "Beta" })];
const dir = (name: string) => ({ name, dir: true, bytes: 0, mtime_ms: 1 });
const file = (name: string) => ({ name, dir: false, bytes: 3, mtime_ms: 1 });

/** A work folder with `src/deep`, which keeps what is put into it. */
function folder(extra: Record<string, unknown> = {}) {
  const inside: Record<string, ReturnType<typeof dir>[]> = {
    "": [dir("src"), file("a&b.txt")],
    src: [dir("deep")],
    "src/deep": [],
  };
  const at = (url: URL) => url.searchParams.get("path") ?? "";
  return fakeApi({
    "GET /workdir": (_b: unknown, _p: unknown, url: URL) => ({
      root: "/home/w",
      entries: inside[at(url)],
    }),
    "POST /workdir/upload": (_b: unknown, _p: unknown, url: URL) => {
      const name = url.searchParams.get("name") ?? "";
      inside[at(url)].push(file(name));
      return { ok: true, path: name, name, bytes: 3 };
    },
    "POST /workdir/delete": (b: { paths: string[] }) => {
      inside[""] = inside[""].filter((e) => !b.paths.includes(e.name));
      return { results: b.paths.map((path) => ({ path, ok: true })) };
    },
    ...extra,
  });
}
const sentTo = (api: FakeApi) =>
  api
    .called("POST /workdir/upload")
    .map(({ url: { searchParams: p } }) => [p.get("path"), p.get("name")]);

const zone = () =>
  screen.getByRole("region", { name: t("outputs.work.title") });
const dropping = () => screen.queryByText(t("outputs.work.dropHint")) !== null;
const files = (...names: string[]) => ({
  types: ["Files"],
  files: names.map((n) => new File(["abc"], n)),
});
/** jsdom has no DragEvent: a mouse event says where the pointer went. */
const leave = (relatedTarget: Element) =>
  fireEvent(
    zone(),
    new MouseEvent("dragleave", { bubbles: true, relatedTarget }),
  );
const open = async (name: string) =>
  fireEvent.click(
    await screen.findByRole("button", { name: new RegExp(`^${name}`) }),
  );

beforeEach(() => stubBrowser());
afterEach(() => {
  cleanup();
  resetToasts();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("dragging files into the work folder", () => {
  // FR-out-12
  it("puts them in the folder that is open, and lists them", async () => {
    const api = folder();
    render(<WorkDirBrowser bots={BOTS} />);
    await open("src");
    await screen.findByText("deep");
    fireEvent.dragOver(zone(), { dataTransfer: files() });
    expect(dropping()).toBe(true);
    fireEvent.drop(zone(), { dataTransfer: files("報告.pdf", "圖.png") });
    expect(dropping()).toBe(false);
    expect(await screen.findByText("報告.pdf")).toBeTruthy();
    expect(screen.getByText("圖.png")).toBeTruthy();
    expect(sentTo(api)).toEqual([
      ["src", "報告.pdf"],
      ["src", "圖.png"],
    ]);
    expect(currentToasts()[0].text).toBe(t("outputs.work.uploaded", { n: 2 }));
  });

  it("stops asking to drop when the files are dragged away, not when they pass over a row", async () => {
    folder();
    render(<WorkDirBrowser bots={BOTS} />);
    const row = await screen.findByText("a&b.txt");
    fireEvent.dragOver(zone(), { dataTransfer: files() });
    leave(row);
    expect(dropping()).toBe(true);
    leave(document.body);
    expect(dropping()).toBe(false);
  });

  it("leaves words dragged over the page alone", async () => {
    const api = folder();
    render(<WorkDirBrowser bots={BOTS} />);
    await screen.findByText("a&b.txt");
    const words = { types: ["text/plain"], files: [] };
    expect(fireEvent.dragOver(zone(), { dataTransfer: words })).toBe(true);
    expect(dropping()).toBe(false);
    fireEvent.drop(zone(), { dataTransfer: words });
    expect(api.called("POST /workdir/upload")).toEqual([]);
  });
});

describe("the rows of the work folder", () => {
  it("downloads a file under its own name, whatever is in it", async () => {
    folder();
    const got: [string, string][] = [];
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (
      this: HTMLAnchorElement,
    ) {
      got.push([this.getAttribute("href") ?? "", this.download]);
    });
    render(<WorkDirBrowser bots={BOTS} />);
    fireEvent.click(
      await screen.findByRole("button", {
        name: `${t("outputs.download")} a&b.txt`,
      }),
    );
    expect(got).toHaveLength(1);
    const url = new URL(got[0][0], "http://x");
    expect(url.searchParams.get("path")).toBe("a&b.txt");
    expect(url.searchParams.get("download")).toBe("1");
    expect(got[0][1]).toBe("a&b.txt");
    expect(document.querySelector("a[download]")).toBeNull();
  });

  it("goes up one folder at a time through the path", async () => {
    folder();
    render(<WorkDirBrowser bots={BOTS} />);
    await open("src");
    await open("deep");
    expect(await screen.findByText(t("outputs.work.empty"))).toBeTruthy();
    const path = within(
      screen.getByRole("navigation", { name: t("outputs.work.path") }),
    );
    fireEvent.click(path.getByRole("button", { name: "src" }));
    expect(await screen.findByText("deep")).toBeTruthy();
    expect(path.queryByRole("button", { name: "deep" })).toBeNull();
  });

  it("starts at the top of the other Bot's folder with nothing picked", async () => {
    const api = folder();
    render(<WorkDirBrowser bots={BOTS} />);
    await open("src");
    fireEvent.click(await screen.findByRole("checkbox"));
    expect(screen.getByText(t("outputs.work.selected", { n: 1 }))).toBeTruthy();
    pickOption(t("outputs.filter.bot"), "Beta");
    await screen.findByText("a&b.txt");
    expect(screen.queryByText(t("outputs.work.selected", { n: 1 }))).toBeNull();
    const last = api.called("GET /workdir").at(-1)?.url.searchParams;
    expect(last?.get("bot")).toBe("2");
    expect(last?.get("path") ?? "").toBe("");
  });

  it("deletes a folder from its own menu only after asking", async () => {
    const api = folder();
    render(<WorkDirBrowser bots={BOTS} />);
    await screen.findByText("a&b.txt");
    const more = { name: t("common.more") };
    fireEvent.click(screen.getAllByRole("button", more)[0]);
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("outputs.work.deleteSelected") }),
    );
    expect(screen.getByText(t("outputs.work.confirmFolder"))).toBeTruthy();
    expect(api.called("POST /workdir/delete")).toEqual([]);
    const dialog = within(screen.getByRole("dialog"));
    fireEvent.click(
      dialog.getByRole("button", { name: t("outputs.work.deleteSelected") }),
    );
    await waitFor(() => expect(screen.queryByText("src")).toBeNull());
    expect(api.called("POST /workdir/delete")[0].body).toMatchObject({
      paths: ["src"],
    });
    expect(screen.getByText("a&b.txt")).toBeTruthy();
  });
});

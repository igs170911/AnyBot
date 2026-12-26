import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { Project } from "../../lib/api/projects";
import { emit } from "../../lib/events.testutil";
import { type FakeApi, fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot, thread } from "../../lib/fixtures.testutil";
import { pick } from "../../ui/select.testutil";
import { currentToasts, resetToasts } from "../../ui/toastStore";
import { CodePage } from "./CodePage";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

const BOTS = [bot(1, { name: "Ann" }), bot(2, { name: "Ben" })];
const app = (over: Partial<Project> = {}): Project => ({
  dir: "/code/app",
  name: "app",
  there: true,
  git: false,
  check: null,
  threads: [thread(10, 2, { title: "Fix add" })],
  ...over,
});

function page(projects: Project[], more: Record<string, unknown> = {}) {
  const api = fakeApi({
    "GET /projects": { projects },
    "GET /projects/folders": (_: unknown, __: unknown, url: URL) =>
      url.searchParams.get("path") === "/bad"
        ? reply(400, {
            error: "x",
            code: "project_missing",
            params: { path: "/bad" },
          })
        : url.searchParams.get("path")
          ? {
              path: url.searchParams.get("path"),
              up: "/home/me",
              folders: [],
              ready: true,
            }
          : { path: "/home/me", up: "/home", folders: ["site"], ready: false },
    "GET /gate/capabilities": {
      capabilities: [{ id: "files", level: "workspace" }],
    },
    "PUT /gate/capabilities": { capabilities: [] },
    "POST /bots/:id/threads": (_: unknown, p: Record<string, string>) =>
      thread(77, Number(p.id)),
    ...more,
  });
  render(<CodePage bots={BOTS} />);
  return api;
}

const made = (api: FakeApi) => api.called("POST /bots/:id/threads")[0];

describe("CodePage", () => {
  it("lists each project's conversations, five at first, with what each waits for", async () => {
    const many = Array.from({ length: 7 }, (_, i) => thread(20 + i, 1));
    page([
      app({
        threads: [
          thread(10, 2, { title: "Fix add", state: "waiting" }),
          thread(11, 2, { state: "running" }),
          thread(12, 2, { failed: true }),
          thread(13, 2, { unread: true }),
        ],
      }),
      app({ dir: "/gone", name: "gone", there: false, threads: many }),
    ]);
    const row = await screen.findByText("Fix add");
    expect(row.closest("a")?.getAttribute("href")).toBe("#/chat/2/10");
    for (const k of ["waiting", "undone", "unread", "gone"] as const)
      expect(screen.getByText(t(`code.${k}`))).toBeTruthy();
    expect(screen.getByLabelText(t("code.running"))).toBeTruthy();
    // a folder that is gone starts nothing new
    expect(
      screen.queryByLabelText(t("code.newChat", { name: "gone" })),
    ).toBeNull();
    expect(screen.queryByText("Thread26")).toBeNull();
    fireEvent.click(screen.getByText(t("code.all", { n: 7 })));
    expect(screen.getByText("Thread26")).toBeTruthy();
  });

  it("a new conversation goes on with the Bot that worked there last", async () => {
    const api = page([app()]);
    fireEvent.click(
      await screen.findByLabelText(t("code.newChat", { name: "app" })),
    );
    await waitFor(() => expect(window.location.hash).toBe("#/chat/2/77"));
    expect(made(api).path).toBe("/bots/2/threads");
    expect(made(api).body).toEqual({ project: "/code/app" });
  });

  it("says why a conversation could not be made", async () => {
    page([app()], {
      "POST /bots/:id/threads": () => reply(500, { error: "disk full" }),
    });
    fireEvent.click(
      await screen.findByLabelText(t("code.newChat", { name: "app" })),
    );
    await waitFor(() => expect(currentToasts()).toHaveLength(1));
  });

  it("reads again when a conversation moves on, and offers to retry", async () => {
    const api = page([], { "GET /projects": () => reply(500) });
    fireEvent.click(await screen.findByText(t("common.retry")));
    api.on("GET /projects", { projects: [app()] });
    act(() => emit("turn.ended"));
    expect(await screen.findByText("Fix add")).toBeTruthy();
  });
});

describe("OpenProject", () => {
  const open = async () => {
    fireEvent.click(await screen.findByText(t("code.openProject")));
    return screen.findByText("site");
  };
  const start = () =>
    screen.getByRole("button", { name: t("code.start") }) as HTMLButtonElement;

  it("a folder is picked from the list; the Bot may then change files there", async () => {
    const api = page([]);
    const site = await open();
    expect(start().disabled, "the home folder is not a project").toBe(true);
    fireEvent.click(site);
    await waitFor(() => expect(start().disabled).toBe(false));
    pick(t("code.who"), /Ben/);
    await waitFor(() => expect(start().disabled).toBe(false));
    fireEvent.click(start());
    await waitFor(() => expect(window.location.hash).toBe("#/chat/2/77"));
    expect(made(api).body).toEqual({ project: "/home/me/site" });
    expect(api.called("PUT /gate/capabilities")[0].body).toEqual({
      bot: 2,
      capability: "files",
      level: "develop",
    });
  });

  it("left unticked, its permissions stay as they are", async () => {
    const api = page([]);
    fireEvent.click(await open());
    fireEvent.click(
      await screen.findByLabelText(t("code.level", { name: "Ann" })),
    );
    await waitFor(() => expect(start().disabled).toBe(false));
    fireEvent.click(start());
    await waitFor(() => expect(made(api)).toBeTruthy());
    await waitFor(() => expect(window.location.hash).toBe("#/chat/1/77"));
    expect(api.called("PUT /gate/capabilities")).toHaveLength(0);
  });

  it("a Bot that may already work on code is not asked about", async () => {
    page([], {
      "GET /gate/capabilities": {
        capabilities: [{ id: "files", level: "develop" }],
      },
    });
    fireEvent.click(await open());
    await waitFor(() => expect(start().disabled).toBe(false));
    expect(screen.queryByRole("checkbox")).toBeNull();
  });

  it("a folder that is not there is said under the box", async () => {
    page([]);
    await open();
    fireEvent.change(screen.getByRole("textbox"), {
      target: { value: "/bad" },
    });
    expect(
      await screen.findByText(t("err.project_missing", { path: "/bad" })),
    ).toBeTruthy();
    expect(start().disabled).toBe(true);
  });

  it("a project with git also starts a chat in a copy of its own", async () => {
    const api = page([
      app({ git: true, threads: [thread(10, 2, { own: true })] }),
      app({ dir: "/plain", name: "plain" }),
    ]);
    const label = (name: string) => t("code.newCopy", { name });
    fireEvent.click(await screen.findByLabelText(label("app")));
    expect(screen.queryByLabelText(label("plain"))).toBeNull();
    expect(screen.getByText(`Ben · ${t("code.own")}`)).toBeTruthy();
    await waitFor(() => expect(made(api)).toBeTruthy());
    expect(made(api).body).toEqual({ project: "/code/app", own: true });
    await waitFor(() => expect(currentToasts()).toHaveLength(1));
  });

  it("an address of GitHub is got first, then the chat starts there", async () => {
    const api = page([], {
      "POST /projects/clone": () =>
        reply(409, { error: "x", code: "repo_failed", params: { why: "no" } }),
    });
    fireEvent.click(await screen.findByText(t("code.openProject")));
    const box = screen.getByLabelText(t("code.folder"));
    fireEvent.change(box, { target: { value: "https://github.com/me/app" } });
    expect(screen.getByText(t("code.getHint"))).toBeTruthy();
    const get = screen.getByRole("button", { name: t("code.get") });
    await waitFor(() => expect(get).toHaveProperty("disabled", false));
    fireEvent.click(get);
    const why = t("err.repo_failed" as never, { why: "no" } as never);
    expect(await screen.findByText(why)).toBeTruthy();
    expect(made(api)).toBeUndefined();
    api.on("POST /projects/clone", { path: "/home/me/AnyBot/projects/app" });
    fireEvent.click(get);
    await waitFor(() => expect(made(api)).toBeTruthy());
    expect(made(api).body).toEqual({ project: "/home/me/AnyBot/projects/app" });
    // the address itself is never looked up as a folder
    for (const c of api.called("GET /projects/folders"))
      expect(c.url.searchParams.get("path")).toBe("");
  });

  it("sets the command that runs after changes, and says why it could not", async () => {
    let bad = true;
    const api = page([app({ check: "make" })], {
      "PUT /projects/check": () => {
        if (!bad) return { command: "npm test" };
        bad = false;
        return reply(400, {
          error: "x",
          code: "project_check_line",
          params: { n: "500" },
        });
      },
    });
    const shown = t("code.afterShown", { dir: "/code/app", command: "make" });
    expect(await screen.findByText(shown)).toBeTruthy();
    fireEvent.click(screen.getByLabelText(t("code.after", { name: "app" })));
    const box = screen.getByLabelText<HTMLInputElement>(t("code.afterLabel"));
    expect(box.value).toBe("make");
    fireEvent.change(box, { target: { value: "npm test" } });
    fireEvent.click(screen.getByText(t("common.save")));
    expect(
      await screen.findByText(t("err.project_check_line", { n: 500 })),
    ).toBeTruthy();
    fireEvent.click(screen.getByText(t("common.save")));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(api.called("PUT /projects/check")[1]?.body).toEqual({
      dir: "/code/app",
      command: "npm test",
    });
    expect(api.called("GET /projects")).toHaveLength(2);
  });
});

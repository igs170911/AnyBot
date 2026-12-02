import {
  cleanup,
  configure,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { bot, thread } from "./features/shell/fixtures.testutil";
import { t } from "./i18n";
import type { Bot } from "./lib/api";
import { fakeApi, reply } from "./lib/fakeApi.testutil";

vi.mock(
  "./lib/eventStream",
  async () =>
    (await import("./features/shell/events.testutil")).eventStreamMock,
);
vi.mock("./features/chat/ChatView", () => ({
  ChatView: (p: { bot: Bot; threadId?: number; seq?: number }) => (
    <p data-testid="chat">{`chat ${p.bot.name} ${p.threadId ?? "-"} ${p.seq ?? "-"}`}</p>
  ),
}));
vi.mock("./features/manage/ManageShell", () => ({
  ManageShell: (p: { item: string; sub?: string }) => (
    <p data-testid="manage">{`manage ${p.item} ${p.sub ?? "-"}`}</p>
  ),
}));
vi.mock("./features/botdrawer/BotDrawer", () => ({
  BotDrawer: (p: {
    bot: Bot;
    faceEditor: (b: Bot, close: () => void) => React.ReactNode;
  }) => <div data-testid="drawer">{p.faceEditor(p.bot, () => {})}</div>,
  BotDrawerButton: () => <button type="button">drawer-btn</button>,
}));
vi.mock("./features/manage/bots/FaceDialog", () => ({
  FaceDialog: (p: { save: (f: unknown) => void }) => (
    <button type="button" onClick={() => p.save({ shape: "cat" })}>
      save-face
    </button>
  ),
}));
vi.mock("./features/palette/Palette", () => ({
  Palette: () => <i data-testid="palette" />,
}));
vi.mock("./features/tips/Tips", () => ({
  Tips: () => <i data-testid="tips" />,
}));
vi.mock("./avatar/FaceGallery", () => ({
  FaceGallery: () => <p>face gallery</p>,
}));
vi.mock("./ui/DesignSheet", () => ({ DesignSheet: () => <p>design sheet</p> }));

import { App } from "./App";

configure({ asyncUtilTimeout: 5000 });

beforeEach(() => {
  window.location.hash = "#/";
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  }));
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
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
  vi.unstubAllGlobals();
});

function routes(over: Record<string, unknown> = {}) {
  return fakeApi({
    "GET /auth/state": { password_set: true, logged_in: true },
    "GET /setup": { step: null },
    "GET /bots": { bots: [bot(1, { name: "Alpha" })] },
    "GET /groups": { groups: [] },
    "GET /settings/:key": { value: 0, source: "x" },
    "PUT /settings/:key": {},
    "GET /tasks/counts": { waiting: 0, running: 0 },
    "GET /gate/open": { bots: [] },
    "PUT /push/presence": {},
    "GET /threads/:id": thread(7, 1, { title: "Plan" }),
    "GET /bots/:id/threads": { threads: [], next_before: null },
    ...over,
  });
}

describe("App", () => {
  it("logged in and set up: the shell with palette, tips and the chat of the routed Bot", async () => {
    routes();
    window.location.hash = "#/chat/1/7/3";
    render(<App />);
    expect((await screen.findByTestId("chat")).textContent).toBe(
      "chat Alpha 7 3",
    );
    expect(screen.getByTestId("palette")).toBeTruthy();
    expect(screen.getByTestId("tips")).toBeTruthy();
    expect(
      await screen.findByRole("button", {
        name: t("threads.sw.button", { name: "Alpha", title: "Plan" }),
      }),
    ).toBeTruthy();
    expect(
      screen.getByRole("button", { name: t("threads.item.options") }),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "drawer-btn" })).toBeTruthy();
  });

  it("without a thread the title has no thread menu", async () => {
    routes();
    window.location.hash = "#/chat/1";
    render(<App />);
    await screen.findByTestId("chat");
    expect(
      screen.queryByRole("button", { name: t("threads.item.options") }),
    ).toBeNull();
  });

  it("saving a face in the drawer updates the Bot with it", async () => {
    const api = routes({ "PUT /bots/:id": {} });
    window.location.hash = "#/chat/1/7";
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "save-face" }));
    await waitFor(() => expect(api.called("PUT /bots/:id")).toHaveLength(1));
    expect(api.called("PUT /bots/:id")[0].body).toEqual({
      face: { shape: "cat" },
    });
  });

  it("the routes for tasks, usage and files show those pages", async () => {
    routes({
      "GET /tasks": { tasks: [], next: null },
      "GET /usage": { days: [], tools: [] },
      "GET /files": { files: [], next: null },
    });
    window.location.hash = "#/activity";
    render(<App />);
    expect(await screen.findByText(t("tasks.empty"))).toBeTruthy();
    cleanup();
    window.location.hash = "#/usage";
    render(<App />);
    expect(await screen.findByText(t("tasks.usage.empty"))).toBeTruthy();
    cleanup();
    window.location.hash = "#/outputs";
    render(<App />);
    expect(await screen.findByText(t("outputs.empty"))).toBeTruthy();
  });

  it("the manage route renders the manage shell", async () => {
    routes();
    window.location.hash = "#/manage/models/2";
    render(<App />);
    expect((await screen.findByTestId("manage")).textContent).toBe(
      "manage models 2",
    );
  });

  it("the design and faces routes work before anything loads", async () => {
    routes();
    window.location.hash = "#/design";
    render(<App />);
    expect(screen.getByText("design sheet")).toBeTruthy();
    cleanup();
    window.location.hash = "#/faces";
    render(<App />);
    expect(screen.getByText("face gallery")).toBeTruthy();
  });

  it("a host that does not answer shows the offline screen, and retry recovers", async () => {
    let up = false;
    routes({
      "GET /auth/state": () =>
        up ? { password_set: true, logged_in: true } : reply(500, {}),
    });
    render(<App />);
    expect(await screen.findByText(t("pwa.offline.title"))).toBeTruthy();
    up = true;
    fireEvent.click(
      screen.getByRole("button", { name: t("pwa.offline.retry") }),
    );
    expect(await screen.findByText(t("shell.pickBot"))).toBeTruthy();
  });

  it("no password yet: first-run step 1 with the set-password form", async () => {
    const api = routes({
      "GET /auth/state": { password_set: false, logged_in: false },
      "POST /auth/setup": { device_id: "d" },
    });
    render(<App />);
    expect(
      await screen.findByRole("img", { name: t("setup.stepOf", { step: 1 }) }),
    ).toBeTruthy();
    const [a, b] = Array.from(
      document.querySelectorAll<HTMLInputElement>('input[type="password"]'),
    );
    fireEvent.change(a, { target: { value: "longenough1" } });
    fireEvent.change(b, { target: { value: "longenough1" } });
    fireEvent.submit(document.querySelector("form") as HTMLFormElement);
    await waitFor(() => expect(api.called("POST /auth/setup")).toHaveLength(1));
  });

  it("a password but no login shows the login page", async () => {
    routes({ "GET /auth/state": { password_set: true, logged_in: false } });
    render(<App />);
    expect(
      await screen.findByRole("heading", { name: t("auth.login") }),
    ).toBeTruthy();
  });

  it("logged in but not set up: shows the step the server says and leaves it with the new Bot", async () => {
    let step: number | null = 3;
    const api = routes({
      "GET /setup": () => ({ step }),
      "GET /bot-templates": {
        templates: [
          {
            id: "blank",
            label: "Blank",
            description: "",
            face: { shape: "blob", color: "#c06244" },
          },
        ],
      },
      "GET /providers": { providers: [] },
      "POST /bots": { id: 12 },
    });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: /Blank/ }));
    step = null;
    fireEvent.click(screen.getByRole("button", { name: t("setup.startChat") }));
    await waitFor(() => expect(window.location.hash).toBe("#/chat/12"));
    expect(api.called("POST /bots")).toHaveLength(1);
  });

  it("when the setup step cannot be read it assumes set up", async () => {
    routes({ "GET /setup": () => reply(500, {}) });
    render(<App />);
    expect(await screen.findByText(t("shell.pickBot"))).toBeTruthy();
  });
});

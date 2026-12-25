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
import { fakeApi } from "../../lib/fakeApi.testutil";
import { bot, thread } from "../../lib/fixtures.testutil";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

import { ToastHost } from "../../ui/Toast";
import { toast } from "../../ui/toastStore";
import { ThreadSwitcher } from "./ThreadSwitcher";

const B = bot(1, { name: "Alpha" });
let phone = false;

beforeEach(() => {
  phone = false;
  window.location.hash = "#/chat/1/10";
  Element.prototype.scrollIntoView = vi.fn();
  vi.stubGlobal("matchMedia", () => ({
    matches: phone,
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
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const routes = () =>
  fakeApi({
    "GET /bots/:id/threads": {
      threads: [thread(10, 1, { title: "Plan" })],
      next_before: null,
    },
    "GET /threads/:id": thread(10, 1),
    "POST /bots/:id/threads": thread(77, 1),
  });
const btn = () =>
  screen.getByRole("button", {
    name: t("threads.sw.button", { name: "Alpha", title: "Plan" }),
  });

describe("ThreadSwitcher", () => {
  it("opens the list as a popover and closes on Escape", async () => {
    routes();
    render(<ThreadSwitcher bot={B} threadId={10} title="Plan" />);
    expect(screen.queryByRole("dialog")).toBeNull();
    fireEvent.click(btn());
    expect(
      screen.getByRole("dialog", { name: t("threads.sw.label") }).className,
    ).toContain("ts-pop");
    await screen.findByRole("link", { name: /Plan/ });
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("a click outside closes it, a click inside does not", async () => {
    routes();
    render(<ThreadSwitcher bot={B} threadId={10} title="Plan" />);
    fireEvent.click(btn());
    await screen.findByRole("link", { name: /Plan/ });
    fireEvent.mouseDown(screen.getByRole("link", { name: /Plan/ }));
    expect(screen.getByRole("dialog")).toBeTruthy();
    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("復原 in the line at the bottom leaves it open, so the row is seen to come back", async () => {
    routes();
    render(
      <>
        <ThreadSwitcher bot={B} threadId={10} title="Plan" />
        <ToastHost />
      </>,
    );
    act(() => toast.undoable("gone", () => {}));
    fireEvent.click(btn());
    fireEvent.mouseDown(
      screen.getByRole("button", { name: t("ui.toast.undo") }),
    );
    expect(screen.getByRole("dialog")).toBeTruthy();
  });

  it("on a phone it is a bottom sheet with a scrim that closes it", () => {
    phone = true;
    routes();
    render(<ThreadSwitcher bot={B} threadId={10} title="Plan" />);
    fireEvent.click(btn());
    expect(screen.getByRole("dialog").className).toContain("ts-sheet");
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.sw.close") }),
    );
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("Ctrl+N starts a new conversation; Ctrl+Shift+N does not", async () => {
    const api = routes();
    render(<ThreadSwitcher bot={B} threadId={10} title="Plan" />);
    fireEvent.keyDown(document, { key: "n", ctrlKey: true, shiftKey: true });
    expect(api.called("POST /bots/:id/threads")).toHaveLength(0);
    fireEvent.keyDown(document, { key: "n", ctrlKey: true });
    await waitFor(() => expect(window.location.hash).toBe("#/chat/1/77"));
  });

  it("the capsule shows the Bot with a subtle thread subtitle and sets the tab title", async () => {
    routes();
    render(<ThreadSwitcher bot={B} threadId={10} title="Plan" />);
    const pill = screen.getByRole("button", {
      name: t("threads.sw.button", { name: "Alpha", title: "Plan" }),
    });
    expect(pill.textContent).toContain("Alpha");
    expect(pill.textContent).toContain("Plan");
    expect(document.title).toBe("Plan · Alpha");
    await act(async () => {});
  });

  it("omits the subtitle when on an unnamed new chat", async () => {
    routes();
    const label = t("chat.msg.newChat");
    render(<ThreadSwitcher bot={B} threadId={10} title={label} />);
    const pill = screen.getByRole("button", {
      name: t("threads.sw.button", { name: "Alpha", title: label }),
    });
    expect(pill.textContent).toBe("Alpha");
    await act(async () => {});
  });

  it("the list ends with Bot settings, which goes to the Bot's page", async () => {
    routes();
    render(<ThreadSwitcher bot={B} threadId={10} title="Plan" />);
    fireEvent.click(screen.getByRole("button", { name: /Alpha/ }));
    fireEvent.click(
      await screen.findByRole("button", {
        name: t("threads.panel.botSettings"),
      }),
    );
    expect(window.location.hash).toBe("#/manage/bot/1");
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

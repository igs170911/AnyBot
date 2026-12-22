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
import { thread } from "../../lib/fixtures.testutil";
import { closeLive, useLive } from "../../lib/liveStore";
import {
  closeThreadFiles,
  useThreadFilesOpen,
} from "../../lib/threadFilesStore";

import { currentToasts, resetToasts } from "../../ui/toastStore";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

import { ThreadMenu } from "./ThreadMenu";

beforeEach(() => {
  window.location.hash = "#/chat/1/5";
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
  closeThreadFiles();
  resetToasts();
  vi.unstubAllGlobals();
});

const opts = () =>
  screen.findByRole("button", { name: t("threads.item.options") });
const item = (k: Parameters<typeof t>[0]) =>
  fireEvent.click(screen.getByRole("menuitem", { name: t(k) }));

const Probe = () => <i data-testid="live">{JSON.stringify(useLive())}</i>;

describe("ThreadMenu", () => {
  // FR-scr-14
  it("has_the_bots_picture_in_the_menu_and_it_opens_the_drawer", async () => {
    fakeApi({ "GET /threads/:id": thread(5, 1, { title: "T" }) });
    render(
      <>
        <ThreadMenu threadId={5} />
        <Probe />
      </>,
    );
    fireEvent.click(await opts());
    item("threads.live.open");
    expect(screen.getByTestId("live").textContent).toContain('"open":true');
    closeLive();
  });

  it("after going to another conversation it never acts on the one before", async () => {
    let answer = (_: unknown) => {};
    const api = fakeApi({
      "GET /threads/:id": (_b: unknown, p: Record<string, string>) =>
        p.id === "5"
          ? thread(5, 1, { title: "Five" })
          : new Promise((done) => {
              answer = done;
            }),
      "PUT /threads/:id": thread(6, 1),
    });
    const { rerender } = render(<ThreadMenu threadId={5} />);
    fireEvent.click(await opts());
    item("threads.deleteBtn");
    rerender(<ThreadMenu threadId={6} />);
    // the question about conversation 5 is gone, and so is its menu
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(
      screen.queryByRole("button", { name: t("threads.item.options") }),
    ).toBeNull();
    await act(async () => answer(thread(6, 1, { title: "Six" })));
    fireEvent.click(await opts());
    item("threads.item.archive");
    await waitFor(() =>
      expect(api.called("PUT /threads/:id").map((c) => c.path)).toEqual([
        "/threads/6",
      ]),
    );
  });

  it("an archive that fails says why and can be tried again", async () => {
    let broken = true;
    const api = fakeApi({
      "GET /threads/:id": thread(5, 1),
      "PUT /threads/:id": () =>
        broken ? reply(500, { error: "disk is busy" }) : thread(5, 1),
    });
    render(<ThreadMenu threadId={5} />);
    fireEvent.click(await opts());
    item("threads.item.archive");
    await waitFor(() =>
      expect(currentToasts()[0]?.text).toContain("disk is busy"),
    );
    expect(window.location.hash).toBe("#/chat/1/5");
    broken = false;
    act(() => currentToasts()[0]?.retry?.());
    await waitFor(() => expect(window.location.hash).toBe("#/chat/1"));
    expect(api.called("PUT /threads/:id")).toHaveLength(2);
  });

  it("a menu that could not be loaded is asked for again when it is pressed", async () => {
    const api = fakeApi({ "GET /threads/:id": () => reply(500, {}) });
    render(<ThreadMenu threadId={5} />);
    fireEvent.click(await opts());
    await waitFor(() =>
      expect(currentToasts()[0]?.text).toBe(t("threads.loadFailed")),
    );
    api.on("GET /threads/:id", thread(5, 1));
    fireEvent.click(await opts());
    await screen.findByRole("menuitem", { name: t("threads.item.archive") });
  });

  it("renders nothing until the thread is loaded", () => {
    fakeApi({});
    const { container } = render(<ThreadMenu threadId={5} />);
    expect(container.textContent).toBe("");
  });

  it("rename opens a dialog and saves the typed title", async () => {
    const api = fakeApi({
      "GET /threads/:id": thread(5, 1, { title: "Old" }),
      "PUT /threads/:id": thread(5, 1),
    });
    render(<ThreadMenu threadId={5} />);
    fireEvent.click(await opts());
    item("threads.item.rename");
    const input = screen.getByLabelText(
      t("threads.item.name"),
    ) as HTMLInputElement;
    expect(input.value).toBe("Old");
    fireEvent.change(input, { target: { value: "New" } });
    fireEvent.click(screen.getByRole("button", { name: t("threads.menu.ok") }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(api.called("PUT /threads/:id")[0].body).toEqual({ title: "New" });
  });

  it("archive stores the flag and returns to the Bot's chat", async () => {
    const api = fakeApi({
      "GET /threads/:id": thread(5, 1),
      "PUT /threads/:id": thread(5, 1),
    });
    render(<ThreadMenu threadId={5} />);
    fireEvent.click(await opts());
    item("threads.item.archive");
    await waitFor(() => expect(window.location.hash).toBe("#/chat/1"));
    expect(api.called("PUT /threads/:id")[0].body).toEqual({ archived: true });
  });

  it("delete asks, can be cancelled, and deletes on confirm", async () => {
    const api = fakeApi({
      "GET /threads/:id": thread(5, 1, { title: "Doomed" }),
      "DELETE /threads/:id": { ok: true },
    });
    render(<ThreadMenu threadId={5} />);
    fireEvent.click(await opts());
    item("threads.deleteBtn");
    expect(
      screen.getByText(t("threads.delete.title", { title: "Doomed" })),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("threads.cancel") }));
    expect(screen.queryByRole("dialog")).toBeNull();
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.item.options") }),
    );
    item("threads.deleteBtn");
    fireEvent.click(within_dialog());
    await waitFor(() =>
      expect(api.called("DELETE /threads/:id")).toHaveLength(1),
    );
    await waitFor(() => expect(window.location.hash).toBe("#/chat/1"));
  });

  it("a failing save shows the error and keeps the dialog", async () => {
    fakeApi({
      "GET /threads/:id": thread(5, 1),
      "PUT /threads/:id": () => reply(500, { error: "x" }),
    });
    render(<ThreadMenu threadId={5} />);
    fireEvent.click(await opts());
    item("threads.item.rename");
    fireEvent.click(screen.getByRole("button", { name: t("threads.menu.ok") }));
    await waitFor(() =>
      expect(document.querySelector(".dialog .error")).toBeTruthy(),
    );
    expect(screen.getByRole("dialog")).toBeTruthy();
  });

  it("files opens the drawer store; a thread event reloads the title", async () => {
    const api = fakeApi({ "GET /threads/:id": thread(5, 1) });
    render(
      <>
        <ThreadMenu threadId={5} />
        <Drawer />
      </>,
    );
    fireEvent.click(await opts());
    item("threads.item.files");
    expect(screen.getByTestId("drawer").textContent).toBe("open");
    emit("thread.renamed", { thread_id: 5 });
    emit("thread.renamed", { thread_id: 99 });
    await waitFor(() => expect(api.called("GET /threads/:id")).toHaveLength(2));
    await act(async () => {});
  });
});

function within_dialog(): HTMLElement {
  const d = screen.getByRole("dialog");
  return Array.from(d.querySelectorAll("button")).find(
    (b) => b.textContent === t("threads.deleteBtn"),
  ) as HTMLElement;
}

function Drawer() {
  return <i data-testid="drawer">{useThreadFilesOpen() ? "open" : "closed"}</i>;
}

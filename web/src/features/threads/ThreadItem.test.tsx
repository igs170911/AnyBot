import {
  cleanup,
  configure,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { thread } from "../shell/fixtures.testutil";
import { type ThreadActions, ThreadItem } from "./ThreadItem";

configure({ asyncUtilTimeout: 5000 });

beforeEach(() => {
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

const acts = (): ThreadActions => ({
  rename: vi.fn(),
  archive: vi.fn(),
  restore: vi.fn(),
  remove: vi.fn(),
});

function row(
  over: Parameters<typeof thread>[2] = {},
  p: {
    current?: boolean;
    archived?: boolean;
    actions?: ThreadActions;
    go?: () => void;
  } = {},
) {
  const actions = p.actions ?? acts();
  const go = p.go ?? vi.fn();
  render(
    <ul>
      <ThreadItem
        t={thread(3, 1, over)}
        current={p.current ?? false}
        archived={p.archived ?? false}
        actions={actions}
        href="#/chat/1/3"
        go={go}
      />
    </ul>,
  );
  return { actions, go };
}
const more = () =>
  screen.getByRole("button", { name: t("threads.item.options") });

describe("ThreadItem", () => {
  it("shows the title as a link to the thread and marks the current one", () => {
    const { go } = row({ title: "Plans" }, { current: true });
    const a = screen.getByRole("link", { name: /Plans/ });
    expect(a.getAttribute("href")).toBe("#/chat/1/3");
    expect(a.getAttribute("aria-current")).toBe("page");
    fireEvent.click(a);
    expect(go).toHaveBeenCalled();
  });

  it("falls back to the new-thread title when untitled", () => {
    row({ title: "" });
    expect(screen.getByText(t("threads.newThread"))).toBeTruthy();
  });

  it.each([
    ["queued", "threads.status.queued"],
    ["waiting", "threads.status.waiting"],
  ] as const)("a %s thread shows its status", (state, key) => {
    row({ state });
    expect(screen.getByText(t(key))).toBeTruthy();
  });

  it("a running thread has a labelled dot; unread dot only when not current", () => {
    row({ state: "running" });
    expect(
      screen.getByRole("img", { name: t("threads.status.running") }),
    ).toBeTruthy();
    cleanup();
    row({ unread: true });
    expect(
      screen.getByRole("img", { name: t("threads.status.unread") }),
    ).toBeTruthy();
    cleanup();
    row({ unread: true }, { current: true });
    expect(
      screen.queryByRole("img", { name: t("threads.status.unread") }),
    ).toBeNull();
  });

  it("an idle thread shows its age", () => {
    row({ updated_ms: Date.now() - 5 * 60_000 });
    expect(screen.getByText(t("threads.age.min", { n: 5 }))).toBeTruthy();
  });

  it("menu: archive and delete call the actions and close the menu", () => {
    const { actions } = row({ title: "A" });
    fireEvent.click(more());
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("threads.item.archive") }),
    );
    expect(actions.archive).toHaveBeenCalledWith(
      expect.objectContaining({ id: 3 }),
    );
    expect(screen.queryByRole("menu")).toBeNull();
    fireEvent.click(more());
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("threads.deleteBtn") }),
    );
    expect(actions.remove).toHaveBeenCalledWith(
      expect.objectContaining({ id: 3 }),
    );
  });

  it("a busy thread cannot be archived and says why", () => {
    const { actions } = row({ state: "running" });
    fireEvent.click(more());
    const item = screen.getByRole("menuitem", {
      name: t("threads.item.archive"),
    }) as HTMLButtonElement;
    expect(item.disabled).toBe(true);
    expect(screen.getByText(t("threads.item.busyHint"))).toBeTruthy();
    fireEvent.click(item);
    expect(actions.archive).not.toHaveBeenCalled();
  });

  it("menu closes on Escape and on a click elsewhere", () => {
    row();
    fireEvent.click(more());
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
    fireEvent.click(more());
    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("rename: Enter commits the typed name; unchanged names do nothing", () => {
    const { actions } = row({ title: "Auto", title_custom: null });
    fireEvent.click(more());
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("threads.item.rename") }),
    );
    const input = screen.getByLabelText(
      t("threads.item.name"),
    ) as HTMLInputElement;
    expect(input.value).toBe("Auto");
    fireEvent.change(input, { target: { value: "Mine" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(actions.rename).toHaveBeenCalledWith(
      expect.objectContaining({ id: 3 }),
      "Mine",
    );
    expect(screen.queryByLabelText(t("threads.item.name"))).toBeNull();
  });

  it("rename: Escape cancels, and blur with the same custom name is a no-op", () => {
    const { actions } = row({ title: "Auto", title_custom: "Mine" });
    fireEvent.click(more());
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("threads.item.rename") }),
    );
    fireEvent.keyDown(screen.getByLabelText(t("threads.item.name")), {
      key: "Escape",
    });
    expect(screen.queryByLabelText(t("threads.item.name"))).toBeNull();
    fireEvent.click(more());
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("threads.item.rename") }),
    );
    fireEvent.blur(screen.getByLabelText(t("threads.item.name")));
    expect(actions.rename).not.toHaveBeenCalled();
  });

  it("an archived row offers restore instead of the menu", () => {
    const { actions } = row({}, { archived: true });
    expect(
      screen.queryByRole("button", { name: t("threads.item.options") }),
    ).toBeNull();
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.item.restore") }),
    );
    expect(actions.restore).toHaveBeenCalled();
  });
});

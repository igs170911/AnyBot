import {
  cleanup,
  createEvent,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { BotGroups } from "./BotGroups";
import { useFolds } from "./railState";

beforeEach(() => {
  localStorage.clear();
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

const GROUPS = [
  { id: 1, name: "Work", sort: 1 },
  { id: 2, name: "Fun", sort: 2 },
];
const BOTS = [bot(1, { name: "Alpha", group_id: 1 }), bot(2, { name: "Beta" })];

function List({ changed }: { changed: () => void }) {
  return (
    <BotGroups
      bots={BOTS}
      answering={{}}
      groups={GROUPS}
      changed={changed}
      newGroup={() => {}}
      folds={useFolds()}
    />
  );
}

function setup(extra: Record<string, unknown> = {}) {
  const api = fakeApi({
    "PUT /groups/:id": {},
    "DELETE /groups/:id": { ok: true },
    "PUT /bots/:id": {},
    ...extra,
  });
  const changed = vi.fn();
  render(<List changed={changed} />);
  return { api, changed };
}
const head = (name: string) =>
  screen.getByRole("button", { name: t("shell.group.options", { name }) });
const menu = (label: string) =>
  fireEvent.click(screen.getByRole("menuitem", { name: label }));

describe("GroupHead (inside BotGroups)", () => {
  it("rename via the menu sends the new name and reloads", async () => {
    const { api, changed } = setup();
    fireEvent.click(head("Work"));
    menu(t("shell.group.rename"));
    const input = screen.getByLabelText(t("shell.group.name"));
    fireEvent.change(input, { target: { value: " Office " } });
    fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(changed).toHaveBeenCalled());
    expect(api.called("PUT /groups/:id")[0].body).toEqual({ name: "Office" });
    await waitFor(() =>
      expect(screen.queryByLabelText(t("shell.group.name"))).toBeNull(),
    );
  });

  it("an unchanged or empty name just closes the editor; Escape cancels", async () => {
    const { api } = setup();
    fireEvent.click(head("Work"));
    menu(t("shell.group.rename"));
    fireEvent.blur(screen.getByLabelText(t("shell.group.name")));
    await waitFor(() =>
      expect(screen.queryByLabelText(t("shell.group.name"))).toBeNull(),
    );
    fireEvent.click(head("Work"));
    menu(t("shell.group.rename"));
    const input = screen.getByLabelText(t("shell.group.name"));
    fireEvent.change(input, { target: { value: "  " } });
    fireEvent.keyDown(input, { key: "Escape" });
    expect(screen.queryByLabelText(t("shell.group.name"))).toBeNull();
    expect(api.called("PUT /groups/:id")).toHaveLength(0);
  });

  it("a rejected rename shows the problem and keeps the editor", async () => {
    setup({ "PUT /groups/:id": () => reply(409, { error: "dup" }) });
    fireEvent.click(head("Work"));
    menu(t("shell.group.rename"));
    const input = screen.getByLabelText(t("shell.group.name"));
    fireEvent.change(input, { target: { value: "Fun" } });
    fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(document.querySelector("p.error")).toBeTruthy());
    expect(screen.getByLabelText(t("shell.group.name"))).toBeTruthy();
  });

  it("double click on the title edits it; the first section cannot go up, the last cannot go down", async () => {
    setup();
    fireEvent.doubleClick(screen.getByRole("button", { name: "Work" }));
    expect(screen.getByLabelText(t("shell.group.name"))).toBeTruthy();
    fireEvent.keyDown(screen.getByLabelText(t("shell.group.name")), {
      key: "Escape",
    });
    fireEvent.click(head("Work"));
    expect(
      (
        screen.getByRole("menuitem", {
          name: t("shell.group.up"),
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
    fireEvent.mouseDown(document.body);
    fireEvent.click(head("Fun"));
    expect(
      (
        screen.getByRole("menuitem", {
          name: t("shell.group.down"),
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
  });

  it("moving a section down sends the direction", async () => {
    const { api, changed } = setup();
    fireEvent.click(head("Work"));
    menu(t("shell.group.down"));
    await waitFor(() => expect(changed).toHaveBeenCalled());
    expect(api.called("PUT /groups/:id")[0].body).toEqual({ move: "down" });
  });

  it("right click on the title opens the menu", () => {
    setup();
    fireEvent.contextMenu(screen.getByRole("button", { name: "Work" }));
    expect(
      screen.getByRole("menu", { name: t("shell.group.actions") }),
    ).toBeTruthy();
  });

  it("deleting a section asks first; cancel keeps it, confirm deletes", async () => {
    const { api, changed } = setup();
    fireEvent.click(head("Work"));
    menu(t("shell.group.delete"));
    expect(
      screen.getByText(t("shell.group.deleteTitle", { name: "Work" })),
    ).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: t("shell.group.cancel") }),
    );
    expect(api.called("DELETE /groups/:id")).toHaveLength(0);
    fireEvent.click(head("Work"));
    menu(t("shell.group.delete"));
    const dlg = screen.getByRole("dialog", {
      name: t("shell.group.deleteLabel"),
    });
    fireEvent.click(
      Array.from(dlg.querySelectorAll("button")).find(
        (b) => b.textContent === t("shell.group.delete"),
      ) as HTMLElement,
    );
    await waitFor(() => expect(changed).toHaveBeenCalled());
    expect(api.called("DELETE /groups/:id")[0].path).toBe("/groups/1");
  });
});

function dropEvent(el: Element, type: string, id: string | null) {
  const ev = createEvent[type as "drop"](el);
  Object.defineProperty(ev, "dataTransfer", {
    value: {
      types: id === null ? [] : ["text/bot-id"],
      getData: () => id ?? "",
      setData: vi.fn(),
    },
  });
  fireEvent(el, ev);
  return ev;
}

describe("BotGroups drag and drop", () => {
  // FR-bot-27
  it("dropping a bot row on a section moves the bot into it", async () => {
    const { api, changed } = setup();
    const zone = screen.getByRole("region", { name: "Fun" });
    dropEvent(zone, "dragOver", "2");
    expect(zone.className).toContain("drop");
    dropEvent(zone, "drop", "2");
    await waitFor(() => expect(changed).toHaveBeenCalled());
    expect(api.called("PUT /bots/:id")[0].path).toBe("/bots/2");
    expect(api.called("PUT /bots/:id")[0].body).toEqual({ group_id: 2 });
  });

  it("dropping on the loose block takes the bot out of its section", async () => {
    const { api } = setup();
    dropEvent(screen.getByRole("region", { name: "Bot" }), "drop", "1");
    await waitFor(() => expect(api.called("PUT /bots/:id")).toHaveLength(1));
    expect(api.called("PUT /bots/:id")[0].body).toEqual({ group_id: null });
  });

  it("something that is not a bot is ignored, and leaving clears the highlight", () => {
    const { api } = setup();
    const zone = screen.getByRole("region", { name: "Fun" });
    const over = dropEvent(zone, "dragOver", null);
    expect(over.defaultPrevented).toBe(false);
    dropEvent(zone, "dragOver", "2");
    dropEvent(zone, "dragLeave", "2");
    expect(zone.className).not.toContain("drop");
    dropEvent(zone, "drop", "abc");
    expect(api.called("PUT /bots/:id")).toHaveLength(0);
  });

  it("dragging a row stores its id", () => {
    setup();
    const row = screen
      .getByRole("link", { name: "Beta" })
      .closest("li") as HTMLElement;
    const set = vi.fn();
    const ev = createEvent.dragStart(row);
    Object.defineProperty(ev, "dataTransfer", { value: { setData: set } });
    fireEvent(row, ev);
    expect(set).toHaveBeenCalledWith("text/bot-id", "2");
  });
});

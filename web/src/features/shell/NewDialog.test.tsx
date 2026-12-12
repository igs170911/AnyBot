import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { pickOption, stubBrowser } from "../../ui/browser.testutil";
import { NewDialog, type NewKind } from "./NewDialog";

beforeEach(() => {
  stubBrowser();
  window.location.hash = "#/";
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const face = { shape: "blob", color: "#c06244" };
const BOTS = [
  bot(1, { name: "Alpha" }),
  bot(2, { name: "Beta" }),
  bot(3, { name: "Team", kind: "group" }),
];

function setup(start: NewKind, extra: Record<string, unknown> = {}) {
  const api = fakeApi({
    "GET /bot-templates": {
      templates: [
        { id: "blank", label: "Blank", description: "empty", face },
        { id: "coder", label: "Coder", description: "code", face },
      ],
    },
    "GET /providers": {
      providers: [
        { id: 4, name: "Local", models: ["m1", "m2"] },
        { id: 5, name: "Cloud", models: ["c1"] },
      ],
    },
    "POST /bots": { id: 20, name: "x" },
    "PUT /bots/:id/models": {},
    ...extra,
  });
  const close = vi.fn();
  const changed = vi.fn();
  render(
    <NewDialog start={start} bots={BOTS} close={close} changed={changed} />,
  );
  return { api, close, changed };
}
const start = () =>
  screen.getByRole("button", { name: new RegExp(t("shell.new.start")) });

const nameIt = () =>
  fireEvent.change(screen.getByLabelText(t("shell.new.name")), {
    target: { value: "Bob" },
  });

describe("NewDialog bot tab", () => {
  // FR-bot-5
  it("creates a Bot from the chosen template with the default model, then opens its chat", async () => {
    const { api, close, changed } = setup("bot");
    fireEvent.click(await screen.findByRole("button", { name: /Coder/ }));
    // the template's name is only a hint: nothing is sent until the Bot has a name
    expect(
      (screen.getByLabelText(t("shell.new.name")) as HTMLInputElement).value,
    ).toBe("");
    expect((start() as HTMLButtonElement).disabled).toBe(true);
    fireEvent.change(screen.getByLabelText(t("shell.new.name")), {
      target: { value: " 小程 " },
    });
    fireEvent.click(start());
    await waitFor(() => expect(window.location.hash).toBe("#/chat/20"));
    expect(api.called("POST /bots")[0].body).toEqual({
      name: "小程",
      template: "coder",
    });
    expect(api.called("PUT /bots/:id/models")[0].body).toEqual({
      main: { provider_id: 4, model: "m1", thinking: "auto" },
      fallbacks: [],
    });
    expect(changed).toHaveBeenCalled();
    expect(close).toHaveBeenCalled();
  });

  it("uses the model picked in the list", async () => {
    const { api } = setup("bot");
    await screen.findByRole("button", { name: /Coder/ });
    pickOption(t("shell.new.model"), "Cloud · c1");
    nameIt();
    fireEvent.click(start());
    await waitFor(() =>
      expect(api.called("PUT /bots/:id/models")).toHaveLength(1),
    );
    expect(api.called("PUT /bots/:id/models")[0].body).toMatchObject({
      main: { provider_id: 5, model: "c1" },
    });
  });

  it("a name already used disables start and says so", async () => {
    setup("bot");
    await screen.findByRole("button", { name: /Coder/ });
    fireEvent.change(screen.getByLabelText(t("shell.new.name")), {
      target: { value: " alpha " },
    });
    expect(
      screen.getByText(t("shell.new.taken", { name: "alpha" })),
    ).toBeTruthy();
    expect((start() as HTMLButtonElement).disabled).toBe(true);
  });

  it("pressing Enter in the name field creates the Bot and opens its chat", async () => {
    const { api, close, changed } = setup("bot");
    await screen.findByRole("button", { name: /Coder/ });
    const box = screen.getByLabelText(t("shell.new.name"));
    fireEvent.change(box, { target: { value: "QuickBot" } });
    fireEvent.keyDown(box, { key: "Enter" });
    await waitFor(() => expect(window.location.hash).toBe("#/chat/20"));
    expect(api.called("POST /bots")[0].body).toEqual({
      name: "QuickBot",
      template: "blank",
    });
    expect(changed).toHaveBeenCalled();
    expect(close).toHaveBeenCalled();
  });

  it("a server error is shown and nothing opens", async () => {
    const { close } = setup("bot", {
      "POST /bots": () => reply(500, { error: "disk full" }),
    });
    await screen.findByRole("button", { name: /Coder/ });
    nameIt();
    fireEvent.click(start());
    await waitFor(() =>
      expect(document.querySelector(".new-error")).toBeTruthy(),
    );
    expect(close).not.toHaveBeenCalled();
    expect(window.location.hash).toBe("#/");
  });
});

describe("NewDialog group tab", () => {
  it("needs two Bot members, then creates the group chat and opens it", async () => {
    const { api } = setup("group", { "POST /bots": { id: 30 } });
    expect(screen.queryByLabelText("Team")).toBeNull();
    expect((start() as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(screen.getByRole("checkbox", { name: "Alpha" }));
    expect((start() as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(screen.getByRole("checkbox", { name: "Beta" }));
    fireEvent.change(screen.getByLabelText(t("shell.new.groupName")), {
      target: { value: " Duo " },
    });
    fireEvent.click(start());
    await waitFor(() => expect(window.location.hash).toBe("#/chat/30"));
    expect(api.called("POST /bots")[0].body).toEqual({
      kind: "group",
      name: "Duo",
      members: [1, 2],
    });
  });

  it("unticking a member removes it; a failure shows the error", async () => {
    setup("group", { "POST /bots": () => reply(400, { error: "nope" }) });
    fireEvent.click(screen.getByRole("checkbox", { name: "Alpha" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "Beta" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "Alpha" }));
    expect((start() as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(screen.getByRole("checkbox", { name: "Alpha" }));
    fireEvent.click(start());
    await waitFor(() =>
      expect(document.querySelector(".new-error")).toBeTruthy(),
    );
  });
});

describe("NewDialog chrome", () => {
  it("tabs switch between Bot and group; Escape and the X close", async () => {
    const { close } = setup("bot");
    fireEvent.click(screen.getByRole("tab", { name: t("shell.addGroupChat") }));
    expect(screen.getByLabelText(t("shell.new.groupName"))).toBeTruthy();
    fireEvent.click(screen.getByRole("tab", { name: "Bot" }));
    await screen.findByRole("button", { name: /Coder/ });
    fireEvent.keyDown(document, { key: "Escape" });
    fireEvent.click(
      screen.getByRole("button", { name: t("shell.newDialog.close") }),
    );
    expect(close).toHaveBeenCalledTimes(2);
  });
});

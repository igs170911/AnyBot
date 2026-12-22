//! The ⋯ menu of a Bot in the rail: its memory, a copy of it, a file of it, and stopping it.
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { createRef } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { currentToasts, resetToasts } from "../../ui/toastStore";
import { BotMenu } from "./BotMenu";

beforeEach(() => {
  window.location.hash = "#/";
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function menu(over: Parameters<typeof bot>[1] = {}) {
  const changed = vi.fn();
  const close = vi.fn();
  render(
    <BotMenu
      bot={bot(7, { name: "小 研", ...over })}
      groups={[]}
      changed={changed}
      newGroup={vi.fn()}
      close={close}
      remove={vi.fn()}
      popRef={createRef()}
    />,
  );
  const press = (name: string) =>
    fireEvent.click(screen.getByRole("menuitem", { name }));
  return { changed, close, press };
}

describe("BotMenu", () => {
  it("opens the memory of this Bot", () => {
    const { close, press } = menu();
    press("記憶…");
    expect(close).toHaveBeenCalled();
    expect(window.location.hash).toBe("#/memory/bot/7");
  });

  it("a copy is made and the list looks again; one that fails says why and changes nothing", async () => {
    const api = fakeApi({ "POST /bots/:id/copy": { id: 8, name: "小 研 2" } });
    const { changed, press } = menu();
    press("複製 Bot");
    await waitFor(() => expect(changed).toHaveBeenCalledTimes(1));
    expect(api.called("POST /bots/:id/copy")[0].path).toBe("/bots/7/copy");
    expect(currentToasts().some((x) => x.text.includes("小 研 2"))).toBe(true);

    resetToasts();
    api.on("POST /bots/:id/copy", () => reply(500, { error: "硬碟滿了" }));
    press("複製 Bot");
    await waitFor(() =>
      expect(currentToasts().some((x) => x.text.includes("硬碟滿了"))).toBe(
        true,
      ),
    );
    expect(changed).toHaveBeenCalledTimes(1);
  });

  it("a file of the Bot is saved under its name, holding what the server gave", async () => {
    const pack = { anybot: 1, name: "小 研" };
    fakeApi({ "GET /bots/:id/export": pack });
    const made: Blob[] = [];
    vi.stubGlobal(
      "URL",
      Object.assign(URL, {
        createObjectURL: (b: Blob) => {
          made.push(b);
          return "blob:x";
        },
        revokeObjectURL: () => {},
      }),
    );
    const names: string[] = [];
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (
      this: HTMLAnchorElement,
    ) {
      names.push(this.download);
    });
    const { press } = menu();
    press("匯出 Bot…");
    await waitFor(() => expect(names).toEqual(["小_研.anybot"]));
    expect(JSON.parse(await made[0].text())).toEqual(pack);
  });

  it("stops everything the Bot does", async () => {
    const api = fakeApi({ "POST /bots/:id/stop": { turns: 1, commands: 1 } });
    const { press } = menu();
    press("停止這個 Bot");
    await waitFor(() =>
      expect(api.called("POST /bots/:id/stop")).toHaveLength(1),
    );
    await waitFor(() =>
      expect(currentToasts()[0]?.text).toContain("Bot 已停止"),
    );
  });

  it("a group has no memory, copy or file of its own", () => {
    menu({ kind: "group" });
    expect(screen.queryByRole("menuitem", { name: "記憶…" })).toBeNull();
    expect(screen.queryByRole("menuitem", { name: "匯出 Bot…" })).toBeNull();
    expect(screen.getAllByRole("menuitem").length).toBeGreaterThan(1);
  });
});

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
import { mkBot, stubBrowser } from "../../lib/chatKit.testutil";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { BotDrawer, BotDrawerButton } from "./BotDrawer";
import { closeBotDrawer, openBotDrawer } from "./drawerStore";

vi.mock("../../lib/eventStream", async (orig) =>
  (await import("../../lib/chatKit.testutil")).streamMock(await orig()),
);

let restore = () => {};
beforeEach(() => {
  restore = stubBrowser();
});
afterEach(() => {
  act(() => closeBotDrawer());
  cleanup();
  restore();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const detail = (over = {}) => ({
  ...mkBot(),
  instructions: "be kind",
  threads: 2,
  models: { main: null, fallbacks: [] },
  ...over,
});
const sv = (value: unknown) => ({ value, source: "bot" });
const routes = () => ({
  "GET /bots/:id": detail(),
  "GET /providers": { providers: [] },
  "GET /settings": {
    settings: {
      "bot.permission_mode": sv("ask_all"),
      "tool.shell": sv(true),
    },
  },
  "PUT /bots/:id": detail(),
});
const faceEditor = (_b: unknown, close: () => void) => (
  <button type="button" onClick={close}>
    face-editor
  </button>
);
const open = () => act(() => openBotDrawer());

describe("BotDrawer", () => {
  it("is_hidden_until_the_gear_button_opens_it", () => {
    fakeApi(routes());
    render(
      <>
        <BotDrawerButton />
        <BotDrawer bot={mkBot()} faceEditor={faceEditor} />
      </>,
    );
    expect(screen.queryByRole("dialog")).toBeNull();
    const gear = screen.getByLabelText(t("bots.drawer.title"));
    expect(gear.getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(gear);
    expect(screen.getByRole("dialog")).not.toBeNull();
    expect(gear.getAttribute("aria-expanded")).toBe("true");
  });

  it("shows_instructions_model_and_abilities_of_the_bot", async () => {
    fakeApi(routes());
    render(<BotDrawer bot={mkBot()} faceEditor={faceEditor} />);
    open();
    const text = (await screen.findByLabelText(
      t("bots.instructions"),
    )) as HTMLTextAreaElement;
    expect(text.value).toBe("be kind");
    expect(screen.getByText(t("bots.drawer.model"))).not.toBeNull();
    expect(screen.getByText(t("bots.drawer.abilities"))).not.toBeNull();
    await screen.findByText(t("gate.mode.ask_all"));
    const full = screen.getByText(t("bots.drawer.full"));
    expect(full.closest("a")?.getAttribute("href")).toBe("#/manage/bot/1");
  });

  it("instructions_save_after_typing_pauses", async () => {
    const api = fakeApi(routes());
    render(<BotDrawer bot={mkBot()} faceEditor={faceEditor} />);
    open();
    const text = await screen.findByLabelText(t("bots.instructions"));
    vi.useFakeTimers({ shouldAdvanceTime: true });
    fireEvent.change(text, { target: { value: "be brief" } });
    expect(api.called("PUT /bots/:id")).toHaveLength(0);
    await act(() => vi.advanceTimersByTimeAsync(900));
    const puts = api.called("PUT /bots/:id");
    expect(puts).toHaveLength(1);
    expect(puts[0].body).toEqual({ instructions: "be brief" });
  });

  it("instructions_save_on_blur_and_not_when_unchanged", async () => {
    const api = fakeApi(routes());
    render(<BotDrawer bot={mkBot()} faceEditor={faceEditor} />);
    open();
    const text = await screen.findByLabelText(t("bots.instructions"));
    fireEvent.blur(text);
    expect(api.called("PUT /bots/:id")).toHaveLength(0);
    fireEvent.change(text, { target: { value: "x" } });
    fireEvent.blur(text);
    await waitFor(() => expect(api.called("PUT /bots/:id")).toHaveLength(1));
  });

  it("closing_the_panel_saves_pending_instructions", async () => {
    const api = fakeApi(routes());
    render(<BotDrawer bot={mkBot()} faceEditor={faceEditor} />);
    open();
    const text = await screen.findByLabelText(t("bots.instructions"));
    fireEvent.change(text, { target: { value: "last words" } });
    fireEvent.click(screen.getByLabelText(t("bots.drawer.close")));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(api.called("PUT /bots/:id")[0].body).toEqual({
      instructions: "last words",
    });
  });

  it("scrim_click_and_escape_close_but_escape_yields_to_an_open_list", async () => {
    fakeApi(routes());
    render(<BotDrawer bot={mkBot()} faceEditor={faceEditor} />);
    open();
    await screen.findByLabelText(t("bots.instructions"));
    const list = document.createElement("div");
    list.setAttribute("role", "listbox");
    document.body.appendChild(list);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("dialog")).not.toBeNull();
    list.remove();
    fireEvent.keyDown(document, { key: "a" });
    expect(screen.queryByRole("dialog")).not.toBeNull();
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    open();
    fireEvent.click(screen.getByLabelText(t("bots.drawer.closeScrim")));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("the_face_link_opens_the_face_editor_which_can_close", async () => {
    fakeApi(routes());
    render(<BotDrawer bot={mkBot()} faceEditor={faceEditor} />);
    open();
    fireEvent.click(screen.getByText(t("bots.face")));
    fireEvent.click(screen.getByText("face-editor"));
    expect(screen.queryByText("face-editor")).toBeNull();
  });

  it("a_group_chat_shows_a_note_and_no_face_link", () => {
    const api = fakeApi(routes());
    render(
      <BotDrawer
        bot={mkBot({ kind: "group", id: 9 })}
        faceEditor={faceEditor}
      />,
    );
    open();
    expect(screen.getByText(t("bots.drawer.groupNote"))).not.toBeNull();
    expect(screen.queryByText(t("bots.face"))).toBeNull();
    expect(api.called("GET /settings")).toHaveLength(0);
  });

  it("switching_to_another_bot_starts_with_the_panel_shut", async () => {
    fakeApi(routes());
    const { rerender } = render(
      <BotDrawer bot={mkBot()} faceEditor={faceEditor} />,
    );
    open();
    await screen.findByLabelText(t("bots.instructions"));
    rerender(<BotDrawer bot={mkBot({ id: 2 })} faceEditor={faceEditor} />);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("toggling_an_ability_puts_the_setting", async () => {
    const api = fakeApi({ ...routes(), "PUT /settings/:key": sv(false) });
    render(<BotDrawer bot={mkBot()} faceEditor={faceEditor} />);
    open();
    await screen.findByText(t("gate.mode.ask_all"));
    const sw = screen.getAllByRole("switch")[0];
    fireEvent.click(sw);
    await waitFor(() =>
      expect(api.called("PUT /settings/:key")).toHaveLength(1),
    );
    expect(api.called("PUT /settings/:key")[0].body).toMatchObject({
      value: expect.any(Boolean),
    });
  });

  it("drags_wider_on_a_computer_and_the_focus_still_starts_inside_the_panel", async () => {
    fakeApi(routes());
    vi.stubGlobal("matchMedia", (q: string) => ({
      matches: true,
      media: q,
      addEventListener() {},
      removeEventListener() {},
    }));
    Object.defineProperty(window, "innerWidth", {
      value: 1440,
      configurable: true,
    });
    render(<BotDrawer bot={mkBot()} faceEditor={faceEditor} />);
    open();
    const line = await screen.findByRole("separator", {
      name: t("ui.splitter.drawer"),
    });
    expect(line.getAttribute("aria-valuenow")).toBe("440");
    expect(document.activeElement).not.toBe(line);
    fireEvent.keyDown(line, { key: "ArrowLeft" });
    expect(localStorage.getItem("anybot.width.drawer")).toBe("456");
    fireEvent.doubleClick(line);
    expect(localStorage.getItem("anybot.width.drawer")).toBeNull();
  });

  it("shows_a_retryable_error_when_loading_bot_detail_fails", async () => {
    let fail = true;
    const base = routes();
    fakeApi({
      ...base,
      "GET /bots/:id": () => (fail ? reply(500, {}) : base["GET /bots/:id"]),
    });
    render(<BotDrawer bot={mkBot()} faceEditor={faceEditor} />);
    open();
    expect(await screen.findByRole("alert")).toBeTruthy();
    fail = false;
    fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
    expect(await screen.findByLabelText(t("bots.instructions"))).toBeTruthy();
  });
});

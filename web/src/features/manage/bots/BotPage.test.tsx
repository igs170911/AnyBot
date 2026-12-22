import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { currentToasts, resetToasts } from "../../../ui/toastStore";
import { BotPage } from "./BotPage";
import { BotsPage } from "./BotsPage";
import { ANN, BEN, detail, PAGE_ROUTES } from "./bots.testutil";

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
  window.location.hash = "";
});

function setup(extra: Record<string, unknown> = {}) {
  return fakeApi({
    "GET /bots/:id": () => detail(ANN),
    "PUT /bots/:id": (b: unknown) => detail({ ...ANN, ...(b as object) }),
    ...PAGE_ROUTES,
    ...extra,
  });
}
const openMenu = async () =>
  fireEvent.click(await screen.findByLabelText(t("common.more")));

describe("BotPage header", () => {
  it("renaming_on_blur_puts_the_new_name_and_blank_restores_the_old", async () => {
    const api = setup();
    render(<BotsPage sub="1" />);
    const name = (await screen.findByLabelText(
      t("bots.name"),
    )) as HTMLInputElement;
    fireEvent.change(name, { target: { value: "  " } });
    fireEvent.blur(name);
    expect(name.value).toBe("Ann");
    expect(api.called("PUT /bots/:id")).toHaveLength(0);
    fireEvent.change(name, { target: { value: "Anna" } });
    fireEvent.keyDown(name, { key: "Enter" });
    fireEvent.blur(name);
    await waitFor(() =>
      expect(api.called("PUT /bots/:id")[0]?.body).toEqual({ name: "Anna" }),
    );
  });

  it("words typed in the next box while a save is on its way stay, and so does the cursor", async () => {
    const saved = { ...ANN };
    let answer = () => {};
    setup({
      "PUT /bots/:id": async (b: unknown) => {
        Object.assign(saved, b);
        const now = detail({ ...saved });
        await new Promise<void>((done) => {
          answer = done;
        });
        return now;
      },
    });
    render(<BotsPage sub="1" />);
    const box = (key: Parameters<typeof t>[0]) =>
      screen.getByLabelText(t(key)) as HTMLInputElement;
    await screen.findByLabelText(t("bots.name"));
    for (const [from, to, before, typed] of [
      ["bots.name", "bots.description", "Anna", "looks after the mail"],
      ["bots.description", "bots.instructions", "", "answer in one line"],
      ["bots.instructions", "bots.name", "", "Annabel"],
    ] as const) {
      act(() => box(from).focus());
      if (before) fireEvent.change(box(from), { target: { value: before } });
      act(() => box(to).focus());
      fireEvent.change(box(to), { target: { value: typed } });
      const el = box(to);
      await waitFor(() => answer());
      await act(async () => answer());
      await waitFor(() => expect(currentToasts()[0]?.kind).toBe("saved"));
      expect(box(to)).toBe(el);
      expect(el.value).toBe(typed);
      expect(document.activeElement).toBe(el);
      resetToasts();
    }
  });

  // FR-bot-13
  it("the_menu_pins_copies_and_exports", async () => {
    const api = setup({
      "POST /bots/:id/copy": () => ({
        ...detail(ANN),
        id: 8,
        name: "Ann copy",
      }),
      "GET /bots/:id/export": () => ({ name: "Ann" }),
    });
    vi.stubGlobal(
      "URL",
      Object.assign(URL, {
        createObjectURL: () => "blob:x",
        revokeObjectURL: () => {},
      }),
    );
    const click = vi
      .spyOn(HTMLAnchorElement.prototype, "click")
      .mockImplementation(() => {});
    render(<BotsPage sub="1" />);
    await openMenu();
    fireEvent.click(screen.getByRole("menuitem", { name: t("bots.pin") }));
    await waitFor(() =>
      expect(api.called("PUT /bots/:id")[0]?.body).toEqual({ pinned: true }),
    );
    await openMenu();
    fireEvent.click(screen.getByRole("menuitem", { name: t("ui.pack.copy") }));
    await waitFor(() =>
      expect(api.called("POST /bots/:id/copy")).toHaveLength(1),
    );
    await openMenu();
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("ui.pack.export") }),
    );
    await waitFor(() => expect(click).toHaveBeenCalled());
    expect(api.called("GET /bots/:id/export")).toHaveLength(1);
    click.mockRestore();
  });

  // FR-bot-13
  it("delete_asks_with_the_thread_count_then_deletes_and_goes_back", async () => {
    const api = setup({ "DELETE /bots/:id": { ok: true } });
    render(<BotsPage sub="1" />);
    await openMenu();
    fireEvent.click(screen.getByRole("menuitem", { name: t("bots.delete") }));
    expect(screen.getByText(t("bots.deleteBody", { n: 3 }))).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("common.cancel") }));
    expect(api.called("DELETE /bots/:id")).toHaveLength(0);
    await openMenu();
    fireEvent.click(screen.getByRole("menuitem", { name: t("bots.delete") }));
    fireEvent.click(
      screen.getAllByRole("button", { name: t("bots.delete") })[0],
    );
    await waitFor(() => expect(api.called("DELETE /bots/:id")).toHaveLength(1));
    await waitFor(() => expect(window.location.hash).toBe("#/manage/bot"));
  });

  it("an_unknown_bot_says_not_found", async () => {
    setup({ "GET /bots/:id": () => reply(404, {}) });
    render(<BotsPage sub="77" />);
    expect(await screen.findByText(t("bots.notFound"))).toBeTruthy();
  });
});

describe("BotPage body", () => {
  it("instructions_are_saved_only_when_changed_on_blur", async () => {
    const api = setup();
    render(<BotsPage sub="1" />);
    const box = (await screen.findByLabelText(
      t("bots.instructions"),
    )) as HTMLTextAreaElement;
    expect(box.value).toBe("be nice");
    fireEvent.blur(box);
    expect(api.called("PUT /bots/:id")).toHaveLength(0);
    fireEvent.change(box, { target: { value: "be brief" } });
    fireEvent.blur(box);
    await waitFor(() =>
      expect(api.called("PUT /bots/:id")[0]?.body).toEqual({
        instructions: "be brief",
      }),
    );
  });

  // FR-bot-17
  it("tool_toggles_and_permission_mode_put_bot_settings", async () => {
    const api = setup({
      "PUT /settings/:key": (b: unknown) => ({
        value: (b as { value: unknown }).value,
        source: "bot",
      }),
    });
    render(<BotsPage sub="1" />);
    fireEvent.click(
      await screen.findByRole("switch", { name: t("ui.ability.files") }),
    );
    await waitFor(() =>
      expect(api.called("PUT /settings/:key")).toHaveLength(1),
    );
    const call = api.called("PUT /settings/:key")[0];
    expect(call.path).toBe("/settings/bot.tools.files");
    expect(call.url.searchParams.get("bot")).toBe("1");
    expect(call.body).toEqual({ value: false });
    fireEvent.click(screen.getByLabelText(t("ui.ability.allowAll")));
    await waitFor(() =>
      expect(api.called("PUT /settings/:key")[1]?.body).toEqual({
        value: "allow_all",
      }),
    );
    expect(await screen.findByText(t("gate.rules.modeAllowAll"))).toBeTruthy();
  });

  // FR-bot-13
  it("advanced_card_edits_the_step_limit_and_work_folder_and_restores_to_the_default", async () => {
    const api = setup({
      "PUT /settings/:key": (b: unknown) => ({
        value: (b as { value: unknown }).value,
        source: "bot",
      }),
      "DELETE /settings/:key": { value: 3, source: "default" },
    });
    render(<BotsPage sub="1" />);
    const head = await screen.findByRole("button", {
      name: new RegExp(t("bots.advanced")),
    });
    expect(head.textContent).toContain(t("bots.changedBot", { n: 1 }));
    fireEvent.click(head);
    const steps = screen.getByLabelText(
      t("ui.advanced.maxSteps"),
    ) as HTMLInputElement;
    fireEvent.change(steps, { target: { value: "" } });
    fireEvent.blur(steps);
    fireEvent.change(steps, { target: { value: "75" } });
    fireEvent.blur(steps);
    const workDir = screen.getByLabelText(t("files.workDir"));
    fireEvent.change(workDir, { target: { value: "~/x" } });
    fireEvent.blur(workDir);
    await waitFor(() =>
      expect(
        api.called("PUT /settings/:key").map((c) => [c.path, c.body]),
      ).toEqual([
        ["/settings/bot.max_steps", { value: 75 }],
        ["/settings/bot.work_dir", { value: "~/x" }],
      ]),
    );
    fireEvent.click(
      screen.getByLabelText(
        t("bots.restoreItem", { label: t("ui.advanced.maxSteps") }),
      ),
    );
    await waitFor(() =>
      expect(api.called("DELETE /settings/:key")[0]?.path).toBe(
        "/settings/bot.max_steps",
      ),
    );
    fireEvent.click(head);
    expect(screen.queryByLabelText(t("ui.advanced.maxSteps"))).toBeNull();
  });

  // FR-mem-28
  it("advanced_card_switches_the_background_tidying_of_memory", async () => {
    const api = setup({
      "PUT /settings/:key": (b: unknown) => ({
        value: (b as { value: unknown }).value,
        source: "bot",
      }),
    });
    render(<BotsPage sub="1" />);
    fireEvent.click(
      await screen.findByRole("button", {
        name: new RegExp(t("bots.advanced")),
      }),
    );
    const sw = screen.getByRole("switch", {
      name: t("ui.advanced.memoryCurate"),
    });
    expect(sw.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(sw);
    await waitFor(() =>
      expect(
        api.called("PUT /settings/:key").map((c) => [c.path, c.body]),
      ).toEqual([["/settings/bot.memory.curate", { value: false }]]),
    );
  });

  it("history_restore_reloads_the_bot_and_its_settings", async () => {
    const api = setup({
      "GET /history/bot/:id": {
        changes: [
          {
            seq: 3,
            at_ms: 1,
            actor: "owner",
            kind: "field",
            key: "name",
            before: "Old",
            after: "Ann",
            restorable: true,
          },
        ],
      },
      "POST /history/:seq/revert": { ok: true },
    });
    render(<BotsPage sub="1" />);
    fireEvent.click(await screen.findByText(t("ui.history.title")));
    const before = api.called("GET /bots/:id").length;
    const settingsBefore = api.called("GET /settings").length;
    fireEvent.click(await screen.findByTitle(t("ui.history.restore")));
    await waitFor(() =>
      expect(api.called("POST /history/:seq/revert")).toHaveLength(1),
    );
    await waitFor(() =>
      expect(api.called("GET /bots/:id").length).toBe(before + 1),
    );
    expect(api.called("GET /settings").length).toBeGreaterThan(settingsBefore);
  });

  // FR-set-7
  it("the_default_page_shows_shared_settings_without_a_bot", async () => {
    const api = setup();
    render(<BotsPage sub="default" />);
    expect(await screen.findByText(t("ui.ability.title"))).toBeTruthy();
    expect(api.called("GET /settings")[0].url.searchParams.get("bot")).toBe(
      "default",
    );
    // the rules list loads on its own, after the title can already be seen
    await waitFor(() =>
      expect(api.called("GET /gate/rules")).not.toHaveLength(0),
    );
    expect(api.called("GET /gate/rules")[0].url.searchParams.get("bot")).toBe(
      "0",
    );
    expect(api.called("GET /bots/:id")).toHaveLength(0);
    expect(screen.queryByLabelText(t("bots.instructions"))).toBeNull();
  });

  it("a_failed_settings_load_shows_a_message", async () => {
    setup({ "GET /settings": () => reply(500, {}) });
    render(<BotsPage sub="1" />);
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(
      screen.getByRole("button", { name: t("common.retry") }),
    ).toBeTruthy();
  });
});

describe("Group chat page", () => {
  const GROUP = {
    ...ANN,
    id: 5,
    name: "Team",
    kind: "group" as const,
    members: [2, 1],
  };
  function group() {
    return setup({
      "GET /bots/:id": () => detail(GROUP, { members: [2, 1] }),
      "GET /bots": { bots: [ANN, BEN, GROUP] },
      "PUT /bots/:id/members": { members: [] },
    });
  }

  it("members_that_cannot_be_read_are_not_shown_as_an_empty_group", async () => {
    setup({
      "GET /bots/:id": () => detail(GROUP, { members: [2, 1] }),
      "GET /bots": () => reply(500, {}),
    });
    render(<BotPage who="5" />);
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.queryByText(t("bots.groupMembers"))).toBeNull();
  });

  it("lists_members_first_in_order_and_hides_instructions", async () => {
    group();
    render(<BotsPage sub="5" />);
    await screen.findByText(t("bots.groupMembers"));
    const names = Array.from(
      document.querySelectorAll(".member-row .ui-list-title"),
    ).map((e) => e.textContent);
    expect(names).toEqual(["Ben", "Ann"]);
    expect(screen.queryByLabelText(t("bots.instructions"))).toBeNull();
    expect(
      screen.queryByRole("menuitem", { name: t("ui.pack.copy") }),
    ).toBeNull();
  });

  it("unticking_saves_the_members_and_a_failure_puts_them_back", async () => {
    const api = group();
    render(<BotsPage sub="5" />);
    const ann = await screen.findByRole("switch", { name: "Ann" });
    fireEvent.click(ann);
    await waitFor(() =>
      expect(api.called("PUT /bots/:id/members")[0]?.body).toEqual({
        members: [2],
      }),
    );
    api.on("PUT /bots/:id/members", () => reply(500, {}));
    fireEvent.click(ann);
    await waitFor(() =>
      expect(api.called("PUT /bots/:id/members")).toHaveLength(2),
    );
    await waitFor(() => expect(ann.getAttribute("aria-checked")).toBe("false"));
  });

  it("dragging_a_member_onto_another_reorders_them", async () => {
    const api = group();
    render(<BotsPage sub="5" />);
    await screen.findByText(t("bots.groupMembers"));
    const rows = document.querySelectorAll<HTMLElement>(".member-row");
    fireEvent.dragStart(rows[0]);
    fireEvent.dragOver(rows[1]);
    fireEvent.drop(rows[1]);
    await waitFor(() =>
      expect(api.called("PUT /bots/:id/members")[0]?.body).toEqual({
        members: [1, 2],
      }),
    );
  });
});

describe("BotPage description", () => {
  // FR-bot-14
  it("the_description_saves_on_blur_and_stops_at_200_characters", async () => {
    const api = setup();
    render(<BotsPage sub="1" />);
    const box = (await screen.findByLabelText(
      t("bots.description"),
    )) as HTMLInputElement;
    expect(box.maxLength).toBe(200);
    fireEvent.change(box, { target: { value: " Reads invoices " } });
    fireEvent.blur(box);
    await waitFor(() =>
      expect(api.called("PUT /bots/:id")[0]?.body).toEqual({
        description: "Reads invoices",
      }),
    );
  });

  it("offers a one-click chat button that opens this Bot's conversation", async () => {
    setup();
    render(<BotsPage sub="1" />);
    const chatBtn = await screen.findByRole("button", {
      name: t("bots.chatWith"),
    });
    fireEvent.click(chatBtn);
    expect(window.location.hash).toBe("#/chat/1");
  });
});

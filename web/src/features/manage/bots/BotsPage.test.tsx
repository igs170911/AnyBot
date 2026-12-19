import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../../i18n";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { BotsPage } from "./BotsPage";
import { ANN, BEN, FACE } from "./bots.testutil";

afterEach(() => {
  cleanup();
  window.location.hash = "";
});

const TEMPLATES = {
  templates: [
    { id: "blank", label: "Blank", description: "", face: FACE },
    { id: "coder", label: "Coder", description: "", face: FACE },
  ],
};

describe("BotsPage grid", () => {
  // FR-set-7
  it("lists_each_bot_as_a_link_plus_the_default_tile", async () => {
    fakeApi({
      "GET /bots": (_b: unknown, _p: unknown, url: URL) => ({
        bots: url.searchParams.get("deleted") ? [] : [ANN, BEN],
      }),
    });
    render(<BotsPage />);
    const ann = (await screen.findByText("Ann")).closest("a");
    expect(ann?.getAttribute("href")).toBe("#/manage/bot/1");
    expect(screen.getByText("Ben").closest("a")?.getAttribute("href")).toBe(
      "#/manage/bot/2",
    );
    expect(
      screen.getByText(t("bots.defaultAll")).closest("a")?.getAttribute("href"),
    ).toBe("#/manage/bot/default");
  });

  it("deleted_bots_can_be_restored", async () => {
    let restored = false;
    const api = fakeApi({
      "GET /bots": (_b: unknown, _p: unknown, url: URL) => ({
        bots: url.searchParams.get("deleted") ? (restored ? [] : [BEN]) : [ANN],
      }),
      "POST /bots/:id/restore": () => {
        restored = true;
        return BEN;
      },
    });
    render(<BotsPage />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("bots.restore") }),
    );
    await waitFor(() =>
      expect(api.called("POST /bots/:id/restore")[0]?.path).toBe(
        "/bots/2/restore",
      ),
    );
    await waitFor(() =>
      expect(
        screen.queryByRole("button", { name: t("bots.restore") }),
      ).toBeNull(),
    );
  });

  it("a_failed_load_and_a_failed_restore_show_a_message", async () => {
    let fail = true;
    fakeApi({
      "GET /bots": () => (fail ? reply(500, {}) : { bots: [ANN] }),
    });
    render(<BotsPage />);
    expect(await screen.findByRole("alert")).toBeTruthy();
    fail = false;
    fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
    expect(await screen.findByText("Ann")).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("a_failed_restore_shows_a_message", async () => {
    fakeApi({
      "GET /bots": (_b: unknown, _p: unknown, url: URL) => ({
        bots: url.searchParams.get("deleted") ? [BEN] : [ANN],
      }),
      "POST /bots/:id/restore": () => reply(500, {}),
    });
    render(<BotsPage />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("bots.restore") }),
    );
    expect(await screen.findByRole("alert")).toBeTruthy();
  });
});

describe("NewBotDialog", () => {
  it("creating_posts_name_and_template_and_opens_the_new_bot", async () => {
    const api = fakeApi({
      "GET /bots": { bots: [] },
      "GET /bot-templates": TEMPLATES,
      "POST /bots": { ...ANN, id: 9 },
    });
    render(<BotsPage sub="new" />);
    const create = (await screen.findByRole("button", {
      name: t("bots.create"),
    })) as HTMLButtonElement;
    expect(create.disabled).toBe(true);
    fireEvent.click(await screen.findByRole("button", { name: /Coder/ }));
    fireEvent.change(screen.getByLabelText(t("bots.name")), {
      target: { value: " Zed " },
    });
    fireEvent.click(create);
    await waitFor(() =>
      expect(api.called("POST /bots")[0]?.body).toEqual({
        name: "Zed",
        template: "coder",
      }),
    );
    expect(window.location.hash).toBe("#/manage/bot/9");
  });

  it("cancel_goes_back_to_the_grid_address", async () => {
    fakeApi({ "GET /bots": { bots: [] }, "GET /bot-templates": TEMPLATES });
    render(<BotsPage sub="new" />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("common.cancel") }),
    );
    expect(window.location.hash).toBe("#/manage/bot");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("a_rejected_create_and_missing_templates_show_messages", async () => {
    fakeApi({
      "GET /bots": { bots: [] },
      "GET /bot-templates": () => reply(500, {}),
      "POST /bots": () => reply(400, { error: "name taken" }),
    });
    render(<BotsPage />);
    fireEvent.click(
      await screen.findByRole("button", { name: new RegExp(t("bots.newBot")) }),
    );
    await waitFor(() =>
      expect(document.querySelector(".dialog .msg.bad")).not.toBeNull(),
    );
    fireEvent.change(screen.getByLabelText(t("bots.name")), {
      target: { value: "x" },
    });
    fireEvent.click(screen.getByRole("button", { name: t("bots.create") }));
    await waitFor(() =>
      expect(
        (
          screen.getByRole("button", {
            name: t("bots.create"),
          }) as HTMLButtonElement
        ).disabled,
      ).toBe(false),
    );
    expect(window.location.hash).not.toContain("bot/");
  });
});

describe("BotsPage search", () => {
  // FR-bot-2
  it("more_than_eight_bots_show_a_box_that_matches_name_or_description", async () => {
    const many = Array.from({ length: 9 }, (_, i) => ({
      ...ANN,
      id: 100 + i,
      name: `Bot${i}`,
      description: i === 4 ? "reads invoices" : "",
    }));
    fakeApi({
      "GET /bots": (_b: unknown, _p: unknown, url: URL) => ({
        bots: url.searchParams.get("deleted") ? [] : many,
      }),
    });
    render(<BotsPage />);
    const box = await screen.findByLabelText(t("shell.filter"));
    fireEvent.change(box, { target: { value: "INVOICE" } });
    expect(screen.getByText("Bot4")).toBeTruthy();
    expect(screen.queryByText("Bot3")).toBeNull();
  });
});

describe("BotsPage recently deleted", () => {
  // FR-bot-11
  it("shows_how_many_days_are_left", async () => {
    fakeApi({
      "GET /bots": (_b: unknown, _p: unknown, url: URL) => ({
        bots: url.searchParams.get("deleted")
          ? [{ ...BEN, purge_at_ms: Date.now() + 5 * 86_400_000 - 1000 }]
          : [ANN],
      }),
    });
    render(<BotsPage />);
    expect(await screen.findByText(t("bots.daysLeft", { n: 5 }))).toBeTruthy();
  });
});

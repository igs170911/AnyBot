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
import { BotsPage, type NewBotSlot } from "./BotsPage";
import { ANN, BEN } from "./bots.testutil";

const noNew = () => null;

afterEach(() => {
  cleanup();
  window.location.hash = "";
});

describe("BotsPage grid", () => {
  // FR-set-7
  it("lists_each_bot_as_a_link_plus_the_default_tile", async () => {
    fakeApi({
      "GET /bots": (_b: unknown, _p: unknown, url: URL) => ({
        bots: url.searchParams.get("deleted") ? [] : [ANN, BEN],
      }),
    });
    render(<BotsPage newBot={noNew} />);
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
    render(<BotsPage newBot={noNew} />);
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
    render(<BotsPage newBot={noNew} />);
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
    render(<BotsPage newBot={noNew} />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("bots.restore") }),
    );
    expect(await screen.findByRole("alert")).toBeTruthy();
  });
});

describe("新 Bot", () => {
  const newBot: NewBotSlot = ({ bots, close, changed }) => (
    <div role="dialog">
      <b>{bots.map((b) => b.name).join()}</b>
      <button type="button" onClick={close}>
        close
      </button>
      <button type="button" onClick={changed}>
        changed
      </button>
    </div>
  );

  it("opens_the_shared_dialog_with_the_bots_and_reads_them_again_after", async () => {
    const api = fakeApi({ "GET /bots": { bots: [ANN] } });
    render(<BotsPage newBot={newBot} />);
    await screen.findByRole("link", { name: /Ann/ });
    fireEvent.click(
      screen.getByRole("button", { name: new RegExp(t("bots.newBot")) }),
    );
    expect(screen.getByRole("dialog").textContent).toContain("Ann");
    const before = api.called("GET /bots").length;
    fireEvent.click(screen.getByText("changed"));
    await waitFor(() =>
      expect(api.called("GET /bots").length).toBeGreaterThan(before),
    );
    fireEvent.click(screen.getByText("close"));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("the_new_address_opens_it_and_closing_goes_back_to_the_grid", async () => {
    fakeApi({ "GET /bots": { bots: [] } });
    render(<BotsPage sub="new" newBot={newBot} />);
    fireEvent.click(await screen.findByText("close"));
    expect(window.location.hash).toBe("#/manage/bot");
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
    render(<BotsPage newBot={noNew} />);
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
    render(<BotsPage newBot={noNew} />);
    expect(await screen.findByText(t("bots.daysLeft", { n: 5 }))).toBeTruthy();
  });
});

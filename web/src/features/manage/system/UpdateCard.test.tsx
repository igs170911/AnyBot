import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../../i18n";
import type { UpdateStatus } from "../../../lib/api";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { currentToasts, resetToasts } from "../../../ui/toastStore";
import { UpdateCard } from "./UpdateCard";

afterEach(cleanup);

const base: UpdateStatus = {
  current: "0.1.0",
  source_set: true,
  auto_check: true,
  checked: null,
  available: false,
  last: null,
};

const newer: UpdateStatus = {
  ...base,
  checked: {
    at_ms: 1,
    latest: "0.2.0",
    notes: { "zh-TW": "- **更快**的回覆", en: "- faster" },
    auto: true,
  },
  available: true,
};

describe("UpdateCard", () => {
  it("a_switch_that_could_not_be_saved_goes_back_and_moves_when_the_retry_works", async () => {
    const api = fakeApi({
      "GET /system/update": base,
      "PUT /settings/:key": () => reply(500, { error: "disk is full" }),
    });
    render(<UpdateCard />);
    const it = await screen.findByRole("switch", { name: t("update.auto") });
    const on = () => it.getAttribute("aria-checked");
    await waitFor(() => expect(on()).toBe("true"));
    fireEvent.click(it);
    expect(on()).toBe("false");
    await waitFor(() =>
      expect(currentToasts()[0]?.text).toContain("disk is full"),
    );
    expect(on()).toBe("true");
    api.on("PUT /settings/:key", (b: unknown) => b);
    act(() => currentToasts()[0]?.retry?.());
    await waitFor(() => expect(currentToasts()[0]?.kind).toBe("saved"));
    expect(on()).toBe("false");
    resetToasts();
  });

  // FR-set-26
  it("checks_now_and_shows_the_new_version_with_what_changed", async () => {
    const api = fakeApi({
      "GET /system/update": base,
      "POST /system/update/check": newer,
      "PUT /settings/:key": (b: unknown) => b,
    });
    render(<UpdateCard />);
    expect(await screen.findByText(t("update.never"))).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("update.check") }));
    expect(
      await screen.findByText(t("update.available", { version: "0.2.0" })),
    ).toBeTruthy();
    expect(screen.getByText("更快").tagName).toBe("STRONG");
    expect(api.called("POST /system/update/check")).toHaveLength(1);
    fireEvent.click(screen.getByRole("switch", { name: t("update.auto") }));
    await waitFor(() =>
      expect(api.called("PUT /settings/:key")[0]?.body).toEqual({
        value: false,
      }),
    );
  });

  it("shows the verified package location without restarting a managed host", async () => {
    const path = "/var/lib/anybot/updates/installer/anybot.deb";
    fakeApi({
      "GET /system/update": { ...newer, package: "linux-deb" },
      "POST /system/update/install": {
        restarting: false,
        to: "0.2.0",
        package: path,
      },
    });
    render(<UpdateCard />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("update.install") }),
    );
    expect(await screen.findByText(t("update.packageConfirm"))).toBeTruthy();
    const buttons = screen.getAllByRole("button", {
      name: t("update.install"),
    });
    fireEvent.click(buttons[buttons.length - 1]);
    expect(
      await screen.findByText(t("update.packageLinux", { path })),
    ).toBeTruthy();
  });

  // FR-set-26: installs only when asked, after saying a backup comes first
  it("asks_before_updating_and_then_installs", async () => {
    const api = fakeApi({
      "GET /system/update": newer,
      "GET /settings/:key": { value: 7700, source: "default" },
      "POST /system/update/install": () =>
        reply(409, { error: "x", code: "update_none" }),
    });
    render(<UpdateCard />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("update.install") }),
    );
    expect(screen.getByText(t("update.confirmBody"))).toBeTruthy();
    expect(api.called("POST /system/update/install")).toHaveLength(0);
    const dialog = screen.getByRole("dialog");
    const buttons = dialog.querySelectorAll("button");
    fireEvent.click(buttons[buttons.length - 1] as HTMLButtonElement);
    await waitFor(() =>
      expect(api.called("POST /system/update/install")).toHaveLength(1),
    );
    expect(await screen.findByRole("alert")).toBeTruthy();
  });

  // NFR-sys-17
  it("says_no_source_is_set_and_cannot_check", async () => {
    fakeApi({ "GET /system/update": { ...base, source_set: false } });
    render(<UpdateCard />);
    expect(await screen.findByText(t("update.noSource"))).toBeTruthy();
    expect(
      screen.getByRole("button", { name: t("update.check") }),
    ).toHaveProperty("disabled", true);
  });

  // FR-set-26: a failed update says the version before is back; a failed check says why
  it("tells_how_the_last_check_and_update_went", async () => {
    fakeApi({
      "GET /system/update": {
        ...base,
        checked: {
          at_ms: 1,
          error: "update_download",
          detail: "HTTP 404",
          auto: true,
        },
        last: {
          at_ms: 2,
          kind: "update.failed",
          from: "0.1.0",
          to: "0.2.0",
          why: "cannot open the database",
        },
      },
    });
    render(<UpdateCard />);
    expect(
      await screen.findByText(
        t("update.failed", { why: "cannot open the database" }),
      ),
    ).toBeTruthy();
    expect(screen.getByText(/HTTP 404/)).toBeTruthy();
  });

  it("says_which_version_it_updated_to", async () => {
    fakeApi({
      "GET /system/update": {
        ...base,
        last: { at_ms: 2, kind: "update.done", from: "0.0.9", to: "0.1.0" },
      },
    });
    render(<UpdateCard />);
    expect(
      await screen.findByText(t("update.done", { version: "0.1.0" })),
    ).toBeTruthy();
  });
});

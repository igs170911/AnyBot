import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { resetToasts } from "../../../ui/toastStore";
import { ThemeCard } from "./ThemeCard";

const STORED: Record<string, string> = {
  "appearance.theme": "light",
  "appearance.accent": "clay",
  "appearance.density": "loose",
  "appearance.chat": "bot",
};

function base() {
  return {
    "GET /settings/:key": (_b: unknown, p: Record<string, string>) => ({
      value: STORED[p.key ?? ""],
      source: "db",
    }),
    "PUT /settings/:key": { value: 1, source: "db" },
  };
}

beforeEach(() => {
  vi.stubGlobal(
    "matchMedia",
    vi.fn(() => ({
      matches: false,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    })),
  );
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
  for (const n of ["accent", "density", "chat"])
    delete document.documentElement.dataset[n];
});

describe("ThemeCard looks", () => {
  // FR-set-10
  it("picking_an_accent_paints_it_and_saves_it_for_this_device", async () => {
    const api = fakeApi(base());
    render(<ThemeCard />);
    const indigo = await screen.findByLabelText(
      t("system.theme.accents.indigo"),
    );
    expect(
      (
        screen.getByLabelText(
          t("system.theme.accents.clay"),
        ) as HTMLInputElement
      ).checked,
    ).toBe(true);
    fireEvent.click(indigo);
    expect(document.documentElement.dataset.accent).toBe("indigo");
    await waitFor(() =>
      expect(api.called("PUT /settings/:key")[0]).toMatchObject({
        path: "/settings/appearance.accent",
        body: { value: "indigo" },
      }),
    );
  });

  // FR-set-10
  it("density_and_chat_colour_are_saved_and_painted", async () => {
    const api = fakeApi(base());
    render(<ThemeCard />);
    fireEvent.click(await screen.findByLabelText(t("system.theme.compact")));
    fireEvent.click(screen.getByLabelText(t("system.theme.quiet")));
    const d = document.documentElement.dataset;
    expect([d.density, d.chat]).toEqual(["compact", "quiet"]);
    await waitFor(() =>
      expect(api.called("PUT /settings/:key").map((c) => c.path)).toEqual([
        "/settings/appearance.density",
        "/settings/appearance.chat",
      ]),
    );
  });

  it("a_rejected_save_puts_the_old_accent_back", async () => {
    fakeApi({ ...base(), "PUT /settings/:key": () => reply(500, {}) });
    render(<ThemeCard />);
    fireEvent.click(
      await screen.findByLabelText(t("system.theme.accents.rose")),
    );
    await waitFor(() =>
      expect(document.documentElement.dataset.accent).toBe("clay"),
    );
    expect(
      (
        screen.getByLabelText(
          t("system.theme.accents.clay"),
        ) as HTMLInputElement
      ).checked,
    ).toBe(true);
  });
});

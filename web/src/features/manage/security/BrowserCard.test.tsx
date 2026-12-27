import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi } from "../../../lib/fakeApi.testutil";
import { resetToasts } from "../../../ui/toastStore";
import { BrowserCard } from "./BrowserCard";

vi.mock("../../../lib/eventStream", () => ({
  onServerEvent: () => () => {},
}));

afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

const BOTS = {
  bots: [
    { id: 7, name: "Ann" },
    { id: 8, name: "Bob" },
  ],
};
const profile = { id: 1, name: "Work", created_ms: 0, bots: [7] };

function routes(
  available: boolean,
  headless: string | null = null,
  blocked: string | null = null,
) {
  return {
    "GET /browser": { available, headless, blocked, profiles: [profile] },
    "GET /bots": BOTS,
    "GET /settings/:key": { value: 12, source: "default" },
  };
}

describe("BrowserCard", () => {
  // FR-br-1
  it("says_so_when_the_machine_has_no_browser", async () => {
    fakeApi(routes(false));
    render(<BrowserCard />);
    expect(
      await screen.findByText(t("security.browser.noBrowser")),
    ).toBeTruthy();
  });

  it("explains_when_system_sandbox_blocks_downloaded_browser", async () => {
    fakeApi(routes(true, null, "userns_blocked"));
    render(<BrowserCard />);
    expect(
      await screen.findByText(t("security.browser.usernsBlocked")),
    ).toBeTruthy();
  });

  // #532: headless is the fallback, and it says why
  it("says_why_the_browser_runs_headless_and_nothing_when_it_has_its_own_screen", async () => {
    fakeApi(routes(true, "no_screen"));
    render(<BrowserCard />);
    expect(
      await screen.findByText(t("security.browser.headlessNoScreen")),
    ).toBeTruthy();
    cleanup();
    fakeApi(routes(true));
    render(<BrowserCard />);
    await screen.findByText("Work");
    expect(
      screen.queryByText(t("security.browser.headlessNoScreen")),
    ).toBeNull();
  });

  it("says_whether_bots_can_drive_the_persons_chrome_and_how_to_let_them", async () => {
    const person = (on: boolean | null) => {
      const r = routes(true);
      fakeApi({
        ...r,
        "GET /browser": { ...r["GET /browser"], person_chrome: on },
      });
      render(<BrowserCard />);
    };
    person(false);
    await screen.findByText(t("security.browser.personOff"));
    expect(screen.getByText(/remote-debugging/)).toBeTruthy();
    expect(
      screen.getByRole("button", { name: t("security.browser.personCopy") }),
    ).toBeTruthy();
    cleanup();
    person(true);
    await screen.findByText(t("security.browser.personOn"));
    expect(screen.queryByText(/remote-debugging/)).toBeNull();
    cleanup();
    // no desktop here: nothing to let
    person(null);
    await screen.findByText("Work");
    expect(screen.queryByText(t("security.browser.person"))).toBeNull();
  });

  // FR-br-2
  it("lists_each_profile_with_the_bots_that_may_use_it", async () => {
    fakeApi(routes(true));
    render(<BrowserCard />);
    expect(await screen.findByText("Work")).toBeTruthy();
    expect(
      screen.getByText(t("security.browser.usedBy", { names: "Ann" })),
    ).toBeTruthy();
  });

  // FR-br-2
  it("adds_a_profile_by_name", async () => {
    const api = fakeApi({
      ...routes(true),
      "POST /browser/profiles": {
        id: 2,
        name: "Shop",
        created_ms: 0,
        bots: [],
      },
    });
    render(<BrowserCard />);
    await screen.findByText("Work");
    fireEvent.click(
      screen.getByRole("button", { name: t("security.browser.add") }),
    );
    fireEvent.change(screen.getByLabelText(t("security.browser.nameLabel")), {
      target: { value: " Shop " },
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("security.browser.create") }),
    );
    await waitFor(() =>
      expect(api.called("POST /browser/profiles")[0].body).toEqual({
        name: "Shop",
      }),
    );
  });

  // FR-br-2
  it("gives_a_profile_to_other_bots", async () => {
    const api = fakeApi({
      ...routes(true),
      "PUT /browser/profiles/:id/bots": { ok: true },
    });
    render(<BrowserCard />);
    await screen.findByText("Work");
    fireEvent.click(
      screen.getByRole("button", { name: t("security.browser.assign") }),
    );
    fireEvent.click(screen.getByRole("switch", { name: "Bob" }));
    fireEvent.click(
      screen.getByRole("button", { name: t("security.browser.save") }),
    );
    await waitFor(() =>
      expect(api.called("PUT /browser/profiles/:id/bots")[0].body).toEqual({
        bots: [7, 8],
      }),
    );
  });

  // FR-br-24
  it("saves_a_setting_when_its_box_is_left", async () => {
    const api = fakeApi({
      ...routes(true),
      "PUT /settings/:key": { value: 20, source: "system" },
    });
    render(<BrowserCard />);
    await screen.findByText("Work");
    fireEvent.click(
      screen.getByRole("button", { name: t("security.browser.advanced") }),
    );
    const label = t("security.browser.openWait");
    await waitFor(() =>
      expect((screen.getByLabelText(label) as HTMLInputElement).value).toBe(
        "12",
      ),
    );
    const box = screen.getByLabelText(label);
    fireEvent.change(box, { target: { value: "20" } });
    fireEvent.blur(box);
    await waitFor(() =>
      expect(api.called("PUT /settings/:key")[0].body).toEqual({ value: 20 }),
    );
  });
});

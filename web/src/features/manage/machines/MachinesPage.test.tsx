import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import type { ServerEvent } from "../../../lib/api";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import type { Machine } from "../../../lib/machinesApi";
import "../../../ui/select.testutil";
import { currentToasts, resetToasts } from "../../../ui/toastStore";
import { MachinesPage } from "./MachinesPage";

let tap: ((e: ServerEvent) => void) | null = null;
vi.mock("../../../lib/eventStream", () => ({
  onServerEvent: (fn: (e: ServerEvent) => void) => {
    tap = fn;
    return () => {
      tap = null;
    };
  },
}));

afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

const caps = {
  os: "linux",
  arch: "x86_64",
  screen: false,
  browser: true,
  sandbox: true,
  version: "0.1.0",
  protocol: 1,
};
const HOST: Machine = {
  id: 1,
  ref: "host",
  name: "studio",
  alias: "",
  is_host: true,
  online: true,
  caps: { ...caps, screen: true },
  version: "0.1.0",
  needs_update: false,
  older: false,
  can_update: false,
  updating: false,
  last_seen_ms: Date.now(),
  fingerprint: "",
};
const NAS: Machine = {
  ...HOST,
  id: 2,
  ref: "2",
  name: "nas",
  alias: "家裡那台",
  is_host: false,
  caps,
  last_seen_ms: null,
};
const DEVICES = {
  devices: [
    {
      id: "d1",
      name: "Chrome on Linux",
      user_agent: "ua",
      ip: "10.0.0.7",
      created_ms: 0,
      last_seen_ms: Date.now(),
      current: true,
    },
    {
      id: "d2",
      name: "Safari on iPhone",
      user_agent: "ua",
      ip: "10.0.0.9",
      created_ms: 0,
      last_seen_ms: Date.now() - 3 * 60_000,
      current: false,
    },
  ],
};

function setup(machines: Machine[] = [HOST, NAS], extra = {}) {
  const api = fakeApi({
    "GET /machines": { machines, host_version: "0.2.0" },
    "GET /devices": DEVICES,
    ...extra,
  });
  render(<MachinesPage />);
  return api;
}

async function viaMenu(row: string, item: string) {
  const line = (await screen.findByText(row)).closest(".ui-list-row");
  fireEvent.click(
    within(line as HTMLElement).getByRole("button", { name: t("common.more") }),
  );
  fireEvent.click(screen.getByRole("menuitem", { name: item }));
}

describe("管理 › 機器", () => {
  // FR-mach-3, FR-mach-6, FR-mach-7
  it("lists_the_host_and_the_hands_with_what_they_can_do_and_whether_they_are_online", async () => {
    setup([HOST, { ...NAS, online: false, needs_update: false }]);
    expect(await screen.findByText("studio")).toBeTruthy();
    expect(screen.getByText("nas (家裡那台)")).toBeTruthy();
    expect(screen.getAllByText(/linux x86_64/).length).toBe(2);
    expect(screen.getByText(/沒有螢幕/)).toBeTruthy();
    expect(screen.getByText(/還沒連上過/)).toBeTruthy();
    expect(screen.getByText(t("machines.offline"))).toBeTruthy();
    expect(screen.getAllByText(t("machines.online")).length).toBe(1);
  });

  // FR-mach-10
  it("says_a_hand_needs_an_update_and_to_which_version", async () => {
    setup([HOST, { ...NAS, needs_update: true, online: false }]);
    expect(await screen.findByText("要更新到 0.2.0")).toBeTruthy();
  });

  it("an_empty_list_and_a_failed_load_are_reported_and_a_machine_event_reloads", async () => {
    const api = setup([HOST]);
    expect(await screen.findByText(t("machines.empty"))).toBeTruthy();
    api.on("GET /machines", { machines: [HOST, NAS], host_version: "0.2.0" });
    act(() => tap?.({ kind: "machine.changed" } as ServerEvent));
    expect(await screen.findByText("nas (家裡那台)")).toBeTruthy();
    cleanup();
    api.on("GET /machines", () => reply(500, {}));
    render(<MachinesPage />);
    expect(await screen.findByText(t("machines.loadFailed"))).toBeTruthy();
  });

  // FR-mach-3, FR-mach-12
  it("renames_a_machine_and_gives_it_an_alias", async () => {
    const api = setup();
    api.on("PATCH /machines/:id", { ...NAS, name: "box" });
    const row = (await screen.findByText("nas (家裡那台)")).closest(
      ".ui-list-row",
    );
    fireEvent.click(
      within(row as HTMLElement).getByRole("button", {
        name: t("machines.edit"),
      }),
    );
    fireEvent.change(screen.getByLabelText(t("machines.name")), {
      target: { value: "box" },
    });
    fireEvent.change(screen.getByLabelText(t("machines.alias")), {
      target: { value: "Build" },
    });
    fireEvent.click(screen.getByRole("button", { name: t("machines.save") }));
    await waitFor(() =>
      expect(api.called("PATCH /machines/:id")).toHaveLength(1),
    );
    expect(api.called("PATCH /machines/:id")[0].body).toEqual({
      name: "box",
      alias: "Build",
    });
  });

  // FR-mach-9
  it("removing_a_hand_asks_first_and_the_host_cannot_be_removed", async () => {
    const api = setup();
    api.on("DELETE /machines/:id", { ok: true });
    await viaMenu("nas (家裡那台)", t("machines.remove"));
    expect(screen.getByText(t("machines.removeBody"))).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("machines.remove") }));
    await waitFor(() =>
      expect(api.called("DELETE /machines/:id")).toHaveLength(1),
    );
    cleanup();
    setup();
    const host = (await screen.findByText("studio")).closest(".ui-list-row");
    expect(
      within(host as HTMLElement).queryByRole("button", {
        name: t("common.more"),
      }),
    ).toBeNull();
  });

  // FR-mach-4
  it("add_one_shows_the_command_with_the_code_and_says_when_it_joined", async () => {
    const api = setup([HOST]);
    api.on("POST /machines/pair-code", {
      code: "123456",
      expires_ms: Date.now() + 600_000,
      command: "anybot join 10.0.0.2 123456",
    });
    fireEvent.click(
      await screen.findByRole("button", { name: t("machines.add") }),
    );
    expect(await screen.findByText("anybot join 10.0.0.2 123456")).toBeTruthy();
    expect(screen.getByText(/123456 ·/)).toBeTruthy();
    expect(screen.getByText(t("machines.waiting"))).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("machines.again") }));
    await waitFor(() =>
      expect(api.called("POST /machines/pair-code")).toHaveLength(2),
    );
    // the new machine shows up on the page behind the dialog
    api.on("GET /machines", { machines: [HOST, NAS], host_version: "0.2.0" });
    act(() => tap?.({ kind: "machine.changed" } as ServerEvent));
    expect(
      await screen.findByText(t("machines.joined", { name: "nas" })),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("machines.done") }));
    expect(screen.queryByText(t("machines.waiting"))).toBeNull();
  });

  it("a_pair_code_that_cannot_be_made_offers_a_retry", async () => {
    setup([HOST], { "POST /machines/pair-code": () => reply(500, {}) });
    fireEvent.click(
      await screen.findByRole("button", { name: t("machines.add") }),
    );
    expect(await screen.findByText(t("machines.codeFailed"))).toBeTruthy();
  });
});

describe("登入過的裝置", () => {
  // FR-mach-17, FR-set-20
  it("names_a_device_nobody_named_by_its_system_and_browser", async () => {
    const mac =
      "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Chrome/143.0 Safari/537.36";
    const row = (id: string, user_agent: string) => ({
      ...DEVICES.devices[1],
      id,
      name: "",
      user_agent,
    });
    setup([HOST], {
      "GET /devices": { devices: [row("a", mac), row("b", "")] },
    });
    expect(await screen.findByText("Mac · Chrome")).toBeTruthy();
    expect(screen.getByText(t("machines.devices.unknown"))).toBeTruthy();
  });

  it("lists_devices_with_ip_and_last_use_and_signs_one_out", async () => {
    const api = setup();
    api.on("DELETE /devices/:id", { ok: true });
    expect(await screen.findByText(/Safari on iPhone/)).toBeTruthy();
    expect(screen.getByText(/IP 10\.0\.0\.9/)).toBeTruthy();
    expect(screen.getByText(/最後使用 3 分鐘前/)).toBeTruthy();
    expect(screen.getByText(/Chrome on Linux · 這台/)).toBeTruthy();
    const row = screen.getByText(/Safari on iPhone/).closest(".ui-list-row");
    fireEvent.click(
      within(row as HTMLElement).getByRole("button", {
        name: t("machines.devices.signOut"),
      }),
    );
    fireEvent.click(
      screen
        .getAllByRole("button", { name: t("machines.devices.signOut") })
        .pop() as HTMLElement,
    );
    await waitFor(() =>
      expect(api.called("DELETE /devices/:id")[0].path).toBe("/devices/d2"),
    );
  });

  // FR-mach-17
  it("sign_out_all_asks_first_and_reloads_the_page", async () => {
    const api = setup();
    api.on("POST /devices/revoke-all", { ok: true });
    const reload = vi.fn();
    vi.stubGlobal("location", { ...window.location, reload });
    fireEvent.click(
      await screen.findByRole("button", {
        name: t("machines.devices.signOutAll"),
      }),
    );
    expect(screen.getByText(t("machines.devices.signOutAllBody"))).toBeTruthy();
    fireEvent.click(
      screen
        .getAllByRole("button", { name: t("machines.devices.signOut") })
        .pop() as HTMLElement,
    );
    await waitFor(() => expect(reload).toHaveBeenCalled());
    expect(api.called("POST /devices/revoke-all")).toHaveLength(1);
  });

  it("an_empty_list_and_a_failed_load_are_reported", async () => {
    setup([HOST, NAS], { "GET /devices": { devices: [] } });
    expect(await screen.findByText(t("machines.devices.empty"))).toBeTruthy();
    cleanup();
    setup([HOST, NAS], { "GET /devices": () => reply(500, {}) });
    expect(
      await screen.findByText(t("machines.devices.loadFailed")),
    ).toBeTruthy();
  });

  // FR-scr-24
  it("a_screen_tool_that_is_not_ready_says_why_with_a_button_that_retries_it", async () => {
    const notReady = {
      ...HOST,
      caps: {
        ...caps,
        screen: true,
        screen_state: {
          ready: false,
          code: "download_failed",
          params: { why: "HTTP 404" },
        },
      },
    };
    const api = setup([notReady, NAS], {
      "POST /machines/:id/screen/retry": {
        ...notReady,
        caps: { ...notReady.caps, screen_state: { ready: true, code: "" } },
      },
    });
    expect(
      await screen.findByText(/螢幕操作還沒準備好：底層下載失敗（HTTP 404）/),
    ).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: t("machines.screenRetry") }),
    );
    await waitFor(() =>
      expect(api.called("POST /machines/:id/screen/retry")).toHaveLength(1),
    );
  });

  // FR-scr-24
  it("a_mac_waiting_for_its_switches_names_the_app_and_a_button_opens_the_settings", async () => {
    const waiting = (app: string) => ({
      ...HOST,
      caps: {
        ...caps,
        screen: true,
        screen_state: {
          ready: false,
          code: "mac_permission",
          params: { missing: ["accessibility"], app },
        },
      },
    });
    const api = setup([waiting("AnyBot"), NAS], {
      "POST /machines/:id/screen/retry": waiting("AnyBot"),
    });
    expect(
      await screen.findByText(/還沒允許「AnyBot」看和操作螢幕/),
    ).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: t("machines.screenOpenSettings") }),
    );
    await waitFor(() =>
      expect(api.called("POST /machines/:id/screen/retry")).toHaveLength(1),
    );
    await waitFor(() =>
      expect(
        currentToasts()
          .map((x) => x.text)
          .join(),
      ).toContain(t("machines.screenOpenedSettings")),
    );
  });

  it("a_program_started_outside_an_app_is_named_as_such", async () => {
    setup([
      {
        ...HOST,
        caps: {
          ...caps,
          screen: true,
          screen_state: {
            ready: false,
            code: "mac_permission",
            params: { missing: ["screen_recording"], app: "" },
          },
        },
      },
      NAS,
    ]);
    expect(
      await screen.findByText(/還沒允許「啟動 AnyBot 的程式」看和操作螢幕/),
    ).toBeTruthy();
  });

  // FR-scr-24
  it("a_ready_screen_tool_says_so_and_offers_no_retry", async () => {
    const ready = {
      ...HOST,
      caps: { ...caps, screen: true, screen_state: { ready: true, code: "" } },
    };
    setup([ready, NAS]);
    expect(await screen.findByText(/螢幕操作：準備好/)).toBeTruthy();
    const line = screen.getByText("studio").closest(".ui-list-row");
    // the host has nothing else in its menu, so there is no menu
    expect(
      within(line as HTMLElement).queryByRole("button", {
        name: t("common.more"),
      }),
    ).toBeNull();
  });

  // FR-scr-4
  it("the_cover_for_card_numbers_is_a_switch_that_is_saved", async () => {
    const api = setup([HOST, NAS], {
      "GET /settings/:key": { value: true, source: "default" },
      "PUT /settings/:key": { value: false, source: "system" },
    });
    const sw = await screen.findByRole("switch", {
      name: t("machines.screenMask"),
    });
    fireEvent.click(sw);
    await waitFor(() =>
      expect(api.called("PUT /settings/:key")[0].body).toEqual({
        value: false,
      }),
    );
  });

  // FR-set-27
  it("older_hands_are_named_and_update_with_one_press", async () => {
    const old = { ...NAS, older: true, can_update: true };
    const pi = { ...NAS, id: 3, ref: "3", name: "pi", alias: "", older: true };
    const api = setup([HOST, old, pi], {
      "POST /machines/update": { ids: [2] },
    });
    expect(
      await screen.findByText(new RegExp(t("machines.olderLine", { n: 2 }))),
    ).toBeTruthy();
    expect(screen.getByText(/pi 要到那台重跑安裝/)).toBeTruthy();
    expect(screen.getAllByText("可以更新到 0.2.0").length).toBe(2);
    fireEvent.click(
      screen.getByRole("button", { name: t("machines.updateAll") }),
    );
    await waitFor(() =>
      expect(api.called("POST /machines/update")[0]?.body).toEqual({
        ids: [2],
      }),
    );
    // one hand from its own menu
    await viaMenu("nas (家裡那台)", t("machines.update"));
    await waitFor(() =>
      expect(api.called("POST /machines/update")).toHaveLength(2),
    );
  });

  it("installs_what_this_computer_lacks_from_its_row", async () => {
    const lacking = {
      ...HOST,
      caps: {
        ...HOST.caps,
        needs: {
          items: [
            { id: "python_libs", state: "missing" },
            { id: "browser", state: "ok" },
          ],
        },
      },
    } as Machine;
    const api = setup([lacking, NAS], {
      "POST /system/needs/install": {
        ok: false,
        command: "sudo sh install.sh",
        failed: null,
        needs: { items: [] },
      },
    });
    fireEvent.click(await screen.findByTestId("install-needs"));
    await waitFor(() =>
      expect(api.called("POST /system/needs/install")).toHaveLength(1),
    );
    // no password window here: the command to run by hand, and the list read again
    expect((await screen.findByTestId("needs-command")).textContent).toContain(
      "sudo sh install.sh",
    );
    await waitFor(() =>
      expect(api.called("GET /machines").length).toBeGreaterThan(1),
    );
  });

  it("a_hand_that_lacks_something_has_no_install_button_here", async () => {
    const hand = {
      ...NAS,
      caps: {
        ...caps,
        needs: { items: [{ id: "python_libs", state: "missing" }] },
      },
    } as Machine;
    setup([HOST, hand]);
    expect(await screen.findByTestId("lacks")).toBeTruthy();
    expect(screen.queryByTestId("install-needs")).toBeNull();
  });
});

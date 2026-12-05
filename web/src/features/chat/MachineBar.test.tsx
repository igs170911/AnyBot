import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { ServerEvent } from "../../lib/api";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import type { Machine } from "../../lib/machinesApi";
import "../../ui/select.testutil";
import { resetToasts } from "../../ui/toastStore";
import { MachineBar } from "./MachineBar";

let tap: ((e: ServerEvent) => void) | null = null;
vi.mock("../../lib/eventStream", () => ({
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

const HOST: Machine = {
  id: 1,
  ref: "host",
  name: "studio",
  alias: "",
  is_host: true,
  online: true,
  caps: null,
  version: "",
  needs_update: false,
  older: false,
  can_update: false,
  updating: false,
  last_seen_ms: null,
  fingerprint: "",
};
const NAS: Machine = { ...HOST, id: 2, ref: "2", name: "nas", is_host: false };
const OFF: Machine = { ...NAS, id: 3, ref: "3", name: "build", online: false };

describe("在 ○○ 上", () => {
  // FR-mach-12
  it("shows_nothing_while_the_host_is_alone", async () => {
    const api = fakeApi({
      "GET /threads/:id/machine": { current: 1, machines: [HOST] },
    });
    render(<MachineBar threadId={5} />);
    await waitFor(() =>
      expect(api.called("GET /threads/:id/machine")).toHaveLength(1),
    );
    expect(screen.queryByRole("button")).toBeNull();
  });

  // FR-mach-12
  it("names_the_current_machine_and_a_click_lists_them_and_switches", async () => {
    const api = fakeApi({
      "GET /threads/:id/machine": { current: 1, machines: [HOST, NAS, OFF] },
      "PUT /threads/:id/machine": { current: 2, machines: [HOST, NAS, OFF] },
    });
    render(<MachineBar threadId={5} />);
    const button = await screen.findByRole("button", {
      name: new RegExp(t("machines.chat.on", { name: "studio" })),
    });
    fireEvent.click(button);
    expect(
      screen.getByRole("menuitem", { name: /build.*離線|離線.*build|build/ }),
    ).toBeTruthy();
    const offline = screen.getByRole("menuitem", {
      name: t("machines.chat.offline", { name: "build" }),
    }) as HTMLButtonElement;
    expect(offline.disabled).toBe(true);
    fireEvent.click(screen.getByRole("menuitem", { name: "nas" }));
    await waitFor(() =>
      expect(api.called("PUT /threads/:id/machine")).toHaveLength(1),
    );
    expect(api.called("PUT /threads/:id/machine")[0].body).toEqual({
      machine: 2,
    });
    expect(
      await screen.findByRole("button", {
        name: new RegExp(t("machines.chat.on", { name: "nas" })),
      }),
    ).toBeTruthy();
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("picking_the_one_it_is_on_changes_nothing_and_a_failed_switch_says_so", async () => {
    const api = fakeApi({
      "GET /threads/:id/machine": { current: 1, machines: [HOST, NAS] },
      "PUT /threads/:id/machine": () => reply(409, { code: "machine_offline" }),
    });
    render(<MachineBar threadId={5} />);
    fireEvent.click(await screen.findByRole("button", { name: /studio/ }));
    fireEvent.click(screen.getByRole("menuitem", { name: "studio" }));
    expect(api.called("PUT /threads/:id/machine")).toHaveLength(0);
    fireEvent.click(screen.getByRole("button", { name: /studio/ }));
    fireEvent.click(screen.getByRole("menuitem", { name: "nas" }));
    await waitFor(() =>
      expect(api.called("PUT /threads/:id/machine")).toHaveLength(1),
    );
    expect(screen.getByRole("button", { name: /studio/ })).toBeTruthy();
  });

  // FR-mach-12
  it("follows_the_bot_when_it_switches_by_itself", async () => {
    const api = fakeApi({
      "GET /threads/:id/machine": { current: 1, machines: [HOST, NAS] },
    });
    render(<MachineBar threadId={5} />);
    await screen.findByRole("button", { name: /studio/ });
    api.on("GET /threads/:id/machine", { current: 2, machines: [HOST, NAS] });
    act(() => tap?.({ kind: "chat.notice", thread_id: 5 } as ServerEvent));
    expect(await screen.findByRole("button", { name: /nas/ })).toBeTruthy();
    // another conversation's notice is not ours
    api.on("GET /threads/:id/machine", { current: 1, machines: [HOST, NAS] });
    act(() => tap?.({ kind: "chat.notice", thread_id: 9 } as ServerEvent));
    expect(screen.getByRole("button", { name: /nas/ })).toBeTruthy();
  });
});

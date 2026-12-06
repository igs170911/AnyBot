import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { addressAfter, restartAndReturn } from "./restart";

const here = (port: string) => ({
  protocol: "http:",
  hostname: "10.0.0.5",
  port,
  hash: "#/manage/system",
});

afterEach(() => vi.unstubAllGlobals());

describe("restart", () => {
  it("a_new_port_means_a_new_address_and_the_same_port_none", () => {
    expect(addressAfter(here("7700"), 7710)).toBe(
      "http://10.0.0.5:7710/#/manage/system",
    );
    expect(addressAfter(here("7700"), 7700)).toBe("");
  });

  // FR-set-18
  it("on_a_new_port_the_page_goes_to_the_new_address", async () => {
    const api = fakeApi({
      "GET /settings/:key": { value: 7710, source: "db" },
      "POST /system/restart": { ok: true },
    });
    const go = vi.fn();
    const reload = vi.fn();
    await restartAndReturn(go, reload, async () => {});
    expect(api.called("POST /system/restart")).toHaveLength(1);
    expect(go.mock.calls[0]?.[0]).toMatch(/:7710\//);
    expect(reload).not.toHaveBeenCalled();
  });

  // FR-set-28
  it("on_the_same_port_the_page_reloads_once_the_server_answers", async () => {
    let tries = 0;
    fakeApi({
      "GET /settings/:key": {
        value: Number(window.location.port || 80),
        source: "db",
      },
      "POST /system/restart": { ok: true },
      "GET /auth/state": () =>
        ++tries < 3 ? reply(502, {}) : { password_set: true, logged_in: true },
    });
    const go = vi.fn();
    const reload = vi.fn();
    await restartAndReturn(go, reload, async () => {});
    expect(tries).toBe(3);
    expect(reload).toHaveBeenCalledTimes(1);
    expect(go).not.toHaveBeenCalled();
  });

  // FR-set-26: installing an update restarts the same way
  it("an_update_install_comes_back_the_same_way", async () => {
    const api = fakeApi({
      "GET /settings/:key": {
        value: Number(window.location.port || 80),
        source: "db",
      },
      "POST /system/update/install": { restarting: true, to: "0.2.0" },
      "GET /auth/state": { password_set: true, logged_in: true },
    });
    const reload = vi.fn();
    await restartAndReturn(
      vi.fn(),
      reload,
      async () => {},
      () => fetch("/api/system/update/install", { method: "POST" }),
    );
    expect(api.called("POST /system/update/install")).toHaveLength(1);
    expect(api.called("POST /system/restart")).toHaveLength(0);
    expect(reload).toHaveBeenCalledTimes(1);
  });
});

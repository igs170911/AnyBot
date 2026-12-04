import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

type Listener = (e: unknown) => void;
class Target {
  l = new Map<string, Listener[]>();
  addEventListener(n: string, f: Listener) {
    this.l.set(n, [...(this.l.get(n) ?? []), f]);
  }
  emit(n: string, e: unknown = {}) {
    for (const f of this.l.get(n) ?? []) f(e);
  }
}

let sw: Target & { controller: unknown; register: ReturnType<typeof vi.fn> };
let reg: Target & {
  waiting: { postMessage: ReturnType<typeof vi.fn> } | null;
  installing: (Target & { state: string }) | null;
  update: ReturnType<typeof vi.fn>;
};
const reload = vi.fn();

async function load() {
  vi.resetModules();
  return await import("./pwa");
}

beforeEach(() => {
  reg = Object.assign(new Target(), {
    waiting: null,
    installing: null,
    update: vi.fn().mockResolvedValue(undefined),
  });
  sw = Object.assign(new Target(), {
    controller: {},
    register: vi.fn().mockResolvedValue(reg),
  });
  vi.stubGlobal("navigator", { serviceWorker: sw });
  vi.stubGlobal("isSecureContext", true);
  vi.stubGlobal("location", { reload, hash: "" });
  reload.mockClear();
});
afterEach(() => {
  vi.unstubAllGlobals();
  delete window.__anybotPwa;
});

const settle = () => new Promise((r) => setTimeout(r, 0));

describe("registerWorker", () => {
  // FR-mach-18
  it("registers_sw_js_and_exposes_the_test_hook", async () => {
    const pwa = await load();
    pwa.registerWorker();
    expect(sw.register).toHaveBeenCalledWith("/sw.js", { scope: "/" });
    expect(pwa.updates.get().ready).toBe(false);
    window.__anybotPwa?.offerUpdate();
    expect(pwa.updates.get().ready).toBe(true);
  });

  it("does_nothing_on_plain_http", async () => {
    vi.stubGlobal("isSecureContext", false);
    const pwa = await load();
    pwa.registerWorker();
    expect(sw.register).not.toHaveBeenCalled();
    expect(window.__anybotPwa).toBeDefined();
  });

  it("a_waiting_worker_under_a_controller_is_an_update", async () => {
    reg.waiting = { postMessage: vi.fn() };
    const pwa = await load();
    pwa.registerWorker();
    await settle();
    expect(pwa.updates.get().ready).toBe(true);
  });

  it("the_very_first_install_is_not_an_update", async () => {
    sw.controller = null;
    reg.waiting = { postMessage: vi.fn() };
    const pwa = await load();
    pwa.registerWorker();
    await settle();
    expect(pwa.updates.get().ready).toBe(false);
  });

  it("an_installing_worker_offers_once_it_is_installed", async () => {
    const pwa = await load();
    pwa.registerWorker();
    await settle();
    const w = Object.assign(new Target(), { state: "installing" });
    reg.installing = w;
    reg.emit("updatefound");
    w.emit("statechange");
    expect(pwa.updates.get().ready).toBe(false);
    w.state = "installed";
    w.emit("statechange");
    expect(pwa.updates.get().ready).toBe(true);
  });

  it("a_go_message_moves_the_hash", async () => {
    const pwa = await load();
    pwa.registerWorker();
    sw.emit("message", { data: { type: "GO", hash: "#/chat/3" } });
    expect(location.hash).toBe("#/chat/3");
    sw.emit("message", { data: null });
    sw.emit("message", { data: { type: "GO" } });
    expect(location.hash).toBe("#/chat/3");
  });

  it("checks_for_a_new_build_when_the_tab_becomes_visible", async () => {
    const pwa = await load();
    pwa.registerWorker();
    await settle();
    document.dispatchEvent(new Event("visibilitychange"));
    expect(reg.update).toHaveBeenCalledTimes(1);
  });

  it("a_registration_failure_is_swallowed", async () => {
    sw.register.mockRejectedValue(new Error("no"));
    const pwa = await load();
    pwa.registerWorker();
    await settle();
    expect(pwa.updates.get().ready).toBe(false);
  });
});

describe("applyUpdate", () => {
  it("asks_the_waiting_worker_to_skip_waiting_and_reloads_on_takeover", async () => {
    const postMessage = vi.fn();
    reg.waiting = { postMessage };
    const pwa = await load();
    pwa.registerWorker();
    await settle();
    sw.emit("controllerchange");
    expect(reload).not.toHaveBeenCalled();
    pwa.applyUpdate();
    expect(postMessage).toHaveBeenCalledWith({ type: "SKIP_WAITING" });
    sw.emit("controllerchange");
    sw.emit("controllerchange");
    expect(reload).toHaveBeenCalledTimes(1);
  });

  it("reloads_at_once_when_no_worker_waits", async () => {
    const pwa = await load();
    pwa.applyUpdate();
    expect(reload).toHaveBeenCalledTimes(1);
  });
});

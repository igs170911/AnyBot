import { afterEach, describe, expect, it, vi } from "vitest";
import { setLang } from "../i18n";
import { fakeApi } from "./fakeApi.testutil";
import { disablePush, enablePush, pushSupported } from "./push";

afterEach(() => {
  vi.unstubAllGlobals();
  setLang("zh-TW");
});

function browser(opts: {
  permission?: NotificationPermission;
  json?: Record<string, unknown>;
  old?: { unsubscribe: () => Promise<boolean> } | null;
}) {
  const subscribe = vi.fn(async () => ({
    toJSON: () =>
      opts.json ?? {
        endpoint: "https://p/1",
        keys: { p256dh: "P", auth: "A" },
      },
  }));
  const reg = {
    pushManager: { getSubscription: async () => opts.old ?? null, subscribe },
  };
  vi.stubGlobal("navigator", {
    serviceWorker: { ready: Promise.resolve(reg) },
  });
  vi.stubGlobal("Notification", {
    requestPermission: async () => opts.permission ?? "granted",
  });
  return subscribe;
}

describe("pushSupported", () => {
  it("needs_service_worker_push_manager_and_notification", () => {
    vi.stubGlobal("navigator", { serviceWorker: {} });
    vi.stubGlobal("PushManager", class {});
    vi.stubGlobal("Notification", class {});
    expect(pushSupported()).toBe(true);
    vi.stubGlobal("navigator", {});
    expect(pushSupported()).toBe(false);
  });
});

describe("enablePush", () => {
  it("returns_the_refusal_without_touching_the_server", async () => {
    const api = fakeApi();
    browser({ permission: "denied" });
    expect(await enablePush()).toBe("denied");
    expect(api.calls).toHaveLength(0);
  });

  it("subscribes_with_the_server_key_and_saves_the_subscription", async () => {
    const api = fakeApi({
      "GET /push/key": { key: "AQID-_8" },
      "PUT /push/subscription": { subscribed: true },
    });
    const unsub = vi.fn(async () => true);
    const subscribe = browser({ old: { unsubscribe: unsub } });
    expect(await enablePush()).toBe("granted");
    expect(unsub).toHaveBeenCalled();
    const arg = subscribe.mock.calls[0] as unknown as [
      { userVisibleOnly: boolean; applicationServerKey: Uint8Array },
    ];
    expect(arg[0].userVisibleOnly).toBe(true);
    expect(Array.from(arg[0].applicationServerKey)).toEqual([
      1, 2, 3, 251, 255,
    ]);
    expect(api.called("PUT /push/subscription")[0].body).toEqual({
      endpoint: "https://p/1",
      keys: { p256dh: "P", auth: "A" },
    });
  });

  it("rejects_an_incomplete_subscription", async () => {
    fakeApi({ "GET /push/key": { key: "AAAA" } });
    browser({ json: { endpoint: "https://p/1" } });
    await expect(enablePush()).rejects.toThrow("瀏覽器沒有給出完整的訂閱");
  });
});

describe("disablePush", () => {
  it("drops_the_browser_subscription_and_tells_the_server", async () => {
    const api = fakeApi({ "DELETE /push/subscription": { subscribed: false } });
    const unsub = vi.fn(async () => true);
    browser({ old: { unsubscribe: unsub } });
    await disablePush();
    expect(unsub).toHaveBeenCalled();
    expect(api.called("DELETE /push/subscription")).toHaveLength(1);
  });

  it("still_tells_the_server_when_the_browser_fails", async () => {
    const api = fakeApi({ "DELETE /push/subscription": {} });
    vi.stubGlobal("navigator", {
      serviceWorker: { ready: Promise.reject(new Error("x")) },
    });
    await disablePush();
    expect(api.called("DELETE /push/subscription")).toHaveLength(1);
  });
});

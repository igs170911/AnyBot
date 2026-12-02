import { request } from "./request";

/** Which events a device wants a notification for. */
export type PushKinds = { done: boolean; ask: boolean; approve: boolean };
export type PushStatus = { subscribed: boolean; kinds: PushKinds };

export const pushApi = {
  key: () => request<{ key: string }>("GET", "/push/key"),
  status: () => request<PushStatus>("GET", "/push/subscription"),
  subscribe: (sub: {
    endpoint: string;
    keys: { p256dh: string; auth: string };
  }) => request<PushStatus>("PUT", "/push/subscription", sub),
  unsubscribe: () => request<PushStatus>("DELETE", "/push/subscription"),
  setKinds: (kinds: PushKinds) =>
    request<{ kinds: PushKinds }>("PUT", "/push/kinds", kinds),
  test: () => request<{ sent: boolean }>("POST", "/push/test"),
  /** `thread` is the open thread while the page is visible and focused, else null. */
  presence: (thread: number | null) =>
    request<unknown>("PUT", "/push/presence", { thread_id: thread }),
};

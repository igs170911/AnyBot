import { t } from "../i18n";
import { pushApi } from "./pushApi";

function keyBytes(b64url: string): Uint8Array<ArrayBuffer> {
  const pad = "=".repeat((4 - (b64url.length % 4)) % 4);
  const raw = atob((b64url + pad).replace(/-/g, "+").replace(/_/g, "/"));
  return Uint8Array.from(raw, (c) => c.charCodeAt(0));
}

/** Whether this browser can do push at all. */
export function pushSupported(): boolean {
  return (
    "serviceWorker" in navigator &&
    "PushManager" in window &&
    "Notification" in window
  );
}

/**
 * Ask permission (this must run from the person's click), subscribe with the
 * server's key and save the subscription. Returns the permission the person gave.
 */
export async function enablePush(): Promise<NotificationPermission> {
  const permission = await Notification.requestPermission();
  if (permission !== "granted") return permission;
  const reg = await navigator.serviceWorker.ready;
  const old = await reg.pushManager.getSubscription();
  // A subscription made with another server key cannot be reused.
  await old?.unsubscribe();
  const { key } = await pushApi.key();
  const sub = await reg.pushManager.subscribe({
    userVisibleOnly: true,
    applicationServerKey: keyBytes(key),
  });
  const json = sub.toJSON();
  const keys = json.keys;
  if (!json.endpoint || !keys?.p256dh || !keys.auth)
    throw new Error(t("lib.pushIncomplete"));
  await pushApi.subscribe({
    endpoint: json.endpoint,
    keys: { p256dh: keys.p256dh, auth: keys.auth },
  });
  return permission;
}

/** Drop the browser's subscription and the server's record of it. */
export async function disablePush(): Promise<void> {
  try {
    const reg = await navigator.serviceWorker.ready;
    await (await reg.pushManager.getSubscription())?.unsubscribe();
  } catch {
    // the server's record is what stops the messages
  }
  await pushApi.unsubscribe();
}

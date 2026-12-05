import { useCallback, useEffect, useState } from "react";
import { t } from "../../i18n";
import { isStandalone, sniff } from "../../lib/install";
import {
  type NotifyEnv,
  type NotifyState,
  notifyState,
} from "../../lib/notifyCore";
import { disablePush, enablePush, pushSupported } from "../../lib/push";
import { type PushKinds, pushApi } from "../../lib/pushApi";
import { inShell, shellBridge } from "../../lib/shell";

const ALL: PushKinds = { done: true, ask: true, approve: true };

function permissionNow(): NotificationPermission {
  return "Notification" in window ? Notification.permission : "default";
}

function envOf(subscribed: boolean): NotifyEnv {
  return {
    secure: window.isSecureContext,
    ...pick(),
    standalone: isStandalone(),
    supported: pushSupported(),
    permission: permissionNow(),
    subscribed,
    shell: inShell(),
  };
}

function pick() {
  const { ios } = sniff(
    navigator.userAgent,
    navigator.platform,
    navigator.maxTouchPoints,
  );
  return { ios };
}

/** What the 「通知」 dialog and the menu entry show, and what its controls do. */
export function useNotify() {
  const [subscribed, setSubscribed] = useState(false);
  const [kinds, setKinds] = useState<PushKinds>(ALL);
  const [permission, setPermission] = useState(permissionNow);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const reload = useCallback(() => {
    if (!window.isSecureContext || !pushSupported()) return;
    pushApi
      .status()
      .then((s) => {
        setSubscribed(s.subscribed);
        setKinds(s.kinds);
      })
      .catch(() => {});
  }, []);
  useEffect(reload, [reload]);
  const env = { ...envOf(subscribed), permission };
  const state: NotifyState = notifyState(env);

  const run = async (job: () => Promise<void>) => {
    setBusy(true);
    setMessage("");
    try {
      await job();
    } catch (e) {
      setMessage(e instanceof Error ? e.message : t("notify.failed"));
    } finally {
      setBusy(false);
    }
  };
  const toggle = (on: boolean) =>
    run(async () => {
      if (on) {
        // The browser only shows its permission question for a click, so this is called straight from one.
        const p = await enablePush();
        setPermission(p);
        reload();
      } else {
        await disablePush();
        setSubscribed(false);
      }
    });
  const setKind = (name: keyof PushKinds, value: boolean) =>
    run(async () => {
      const next = { ...kinds, [name]: value };
      setKinds(next);
      await pushApi.setKinds(next);
    });
  const sendTest = () =>
    run(async () => {
      const bridge = shellBridge();
      if (bridge) {
        const body = t("notify.testBody");
        await bridge.notify({ title: "AnyBot", body, url: "", tag: "test" });
      } else await pushApi.test();
      setMessage(t("notify.sent"));
    });
  return { state, kinds, busy, message, toggle, setKind, sendTest, env };
}

export type Notify = ReturnType<typeof useNotify>;

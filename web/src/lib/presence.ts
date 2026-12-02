import { useEffect } from "react";
import { pushApi } from "./pushApi";

const BEAT_MS = 10_000;

/**
 * Tell the server which thread this page is showing while it is visible and
 * focused (so that thread does not also pop a notification), and that it is
 * not when it is hidden or in the background.
 */
export function usePresence(thread: number | undefined) {
  useEffect(() => {
    let last: number | null | undefined;
    const report = (force: boolean) => {
      const active =
        document.visibilityState === "visible" && document.hasFocus();
      const now = active && thread !== undefined ? thread : null;
      if (!force && now === last) return;
      last = now;
      pushApi.presence(now).catch(() => {});
    };
    const change = () => report(false);
    const beat = window.setInterval(() => {
      if (last !== null) report(true);
    }, BEAT_MS);
    report(true);
    document.addEventListener("visibilitychange", change);
    window.addEventListener("focus", change);
    window.addEventListener("blur", change);
    return () => {
      window.clearInterval(beat);
      document.removeEventListener("visibilitychange", change);
      window.removeEventListener("focus", change);
      window.removeEventListener("blur", change);
    };
  }, [thread]);
}

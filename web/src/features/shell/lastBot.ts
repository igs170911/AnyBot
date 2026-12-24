import { useEffect, useRef, useState } from "react";
import { api, type Bot } from "../../lib/api";
import { botHref } from "../../lib/botHref";
import { replace } from "../../lib/router";

const KEY = "device.last_bot";

/** The Bot this device opened last, or null when it has none (or it is gone). */
export function lastOpened(value: unknown, bots: Bot[]): number | null {
  const id = typeof value === "number" ? value : 0;
  return bots.some((b) => b.id === id && b.kind === "bot") ? id : null;
}

/**
 * Each device remembers the Bot it looked at last (a device setting, not a
 * global one). Opening a Bot saves it; opening AnyBot with no Bot chosen goes
 * back to that one, or to 「現在」 when there is none. `want` is false where a list is shown instead (the phone).
 */
export function useLastBot(opts: {
  bots: Bot[] | null;
  open?: number;
  want: boolean;
}) {
  const { bots, open, want } = opts;
  const [saved, setSaved] = useState<unknown>(undefined);
  const stored = useRef<unknown>(undefined);
  useEffect(() => {
    api
      .getSetting(KEY)
      .then((r) => {
        stored.current = r.value;
        setSaved(r.value);
      })
      .catch(() => setSaved(0));
  }, []);
  useEffect(() => {
    if (open === undefined || saved === undefined || stored.current === open)
      return;
    if (!bots?.some((b) => b.id === open && b.kind === "bot")) return;
    stored.current = open;
    setSaved(open);
    api.putSetting(KEY, open).catch(() => {});
  }, [open, bots, saved]);
  useEffect(() => {
    if (!want || open !== undefined || !bots || saved === undefined) return;
    const id = lastOpened(saved, bots);
    const bot = bots.find((b) => b.id === id);
    if (bot) replace(botHref(bot));
    // a device that has opened none yet: a page with something to do, not an empty one
    else if (bots.length > 0) replace("#/now");
  }, [want, open, bots, saved]);
}

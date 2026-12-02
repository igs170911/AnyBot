import { useEffect, useRef } from "react";
import { onServerEvent } from "./eventStream";
import type { SettingChangedBody } from "./generated/events";

/** What a `setting.changed` event says changed (its body, without the values). */
export type SettingChange = Pick<SettingChangedBody, "key" | "owner"> & {
  scope: string;
};

/** The change an event carries, or null if it is not a setting change. */
export function changeOf(e: { kind: string; body: unknown }) {
  if (e.kind !== "setting.changed" || typeof e.body !== "object" || !e.body)
    return null;
  const b = e.body as Partial<SettingChange>;
  if (typeof b.key !== "string") return null;
  return {
    key: b.key,
    scope: String(b.scope ?? ""),
    owner: String(b.owner ?? ""),
  };
}

/**
 * Whether a change can alter what `who` sees: a Bot's own value, or the
 * shared default under it. `who` is a Bot id, or `default`.
 */
export function touchesBot(c: SettingChange, who: string): boolean {
  if (!c.key.startsWith("bot.")) return false;
  if (c.scope === "default") return true;
  return c.scope === "bot" && c.owner === who;
}

/** Call `reload` whenever a setting change (from any tab or device) passes `match`. */
export function useSettingSync(
  match: (c: SettingChange) => boolean,
  reload: () => void,
) {
  const latest = useRef({ match, reload });
  latest.current = { match, reload };
  useEffect(
    () =>
      onServerEvent((e) => {
        const c = changeOf(e);
        if (c && latest.current.match(c)) latest.current.reload();
      }),
    [],
  );
}

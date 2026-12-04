import { t } from "../../../i18n";
import type { Machine } from "../../../lib/machinesApi";
import type { Status } from "../../../ui/StatusPill";
import { ago } from "../security/secrets";

/** The title of a row: the name, and the alias in brackets when it has one. */
export function titleOf(m: Machine): string {
  return m.alias ? `${m.name} (${m.alias})` : m.name;
}

/** What a machine can do, as short facts for the grey line of its row. */
export function facts(m: Machine): string[] {
  const c = m.caps;
  const role = t(m.is_host ? "machines.host" : "machines.hand");
  if (!c) return [role];
  return [
    role,
    `${c.os} ${c.arch}`,
    c.screen ? t("machines.screen") : t("machines.noScreen"),
    c.browser ? t("machines.browser") : t("machines.noBrowser"),
    c.sandbox ? t("machines.sandbox") : t("machines.noSandbox"),
    t("machines.version", { version: c.version || m.version }),
  ];
}

/** The pill of a row: online, offline, or the update it needs. */
export function state(
  m: Machine,
  hostVersion: string,
): { status: Status; label: string } {
  if (m.needs_update) {
    return {
      status: "error",
      label: t("machines.needsUpdate", { version: hostVersion }),
    };
  }
  return m.online
    ? { status: "ok", label: t("machines.online") }
    : { status: "untested", label: t("machines.offline") };
}

/** When it was last heard of, for a machine that is not online. */
export function seen(m: Machine, now: number = Date.now()): string | undefined {
  if (m.is_host || m.online) return undefined;
  return m.last_seen_ms === null
    ? t("machines.never")
    : t("machines.lastSeen", { time: ago(m.last_seen_ms, now) });
}

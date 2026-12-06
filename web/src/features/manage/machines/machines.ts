import { t } from "../../../i18n";
import type { Machine } from "../../../lib/machinesApi";
import { screenWhy } from "../../../lib/screenWhy";
import type { Status } from "../../../ui/StatusPill";
import { ago } from "../security/secrets";

/** The title of a row: the name, and the alias in brackets when it has one. */
export function titleOf(m: Machine): string {
  return m.alias ? `${m.name} (${m.alias})` : m.name;
}

function screenFact(c: NonNullable<Machine["caps"]>): string {
  const s = c.screen_state;
  if (!s) return t("machines.screen");
  return s.ready ? t("machines.screenReady") : t("machines.screenShort");
}

/** The sentence under a row whose screen tool is not ready: why, and what to do. */
export function screenNote(m: Machine): string | null {
  const s = m.caps?.screen ? m.caps.screen_state : undefined;
  if (!s || s.ready) return null;
  return t("machines.screenNot", { why: screenWhy(s.code, s.params) });
}

/** Whether the screen waits for the user to turn on a Mac's switches (the row then offers 「打開權限設定」). */
export function needsMacSwitch(m: Machine): boolean {
  return screenNotReady(m) && m.caps?.screen_state?.code === "mac_permission";
}

/** Whether the row offers 「重試螢幕操作」. */
export function screenNotReady(m: Machine): boolean {
  return Boolean(
    m.caps?.screen && m.caps.screen_state && !m.caps.screen_state.ready,
  );
}

/** What a machine can do, as short facts for the grey line of its row. */
export function facts(m: Machine): string[] {
  const c = m.caps;
  const role = t(m.is_host ? "machines.host" : "machines.hand");
  if (!c) return [role];
  return [
    role,
    `${c.os} ${c.arch}`,
    c.screen ? screenFact(c) : t("machines.noScreen"),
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
  if (m.updating) {
    return { status: "running", label: t("machines.updating") };
  }
  if (m.needs_update) {
    return {
      status: "error",
      label: t("machines.needsUpdate", { version: hostVersion }),
    };
  }
  if (m.older) {
    return {
      status: "wait",
      label: t("machines.older", { version: hostVersion }),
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

/** The hands older than the host: which update themselves, and the names of the ones that cannot (FR-set-27). */
export function olderHands(machines: Machine[]): {
  count: number;
  can: number[];
  cannot: string[];
} {
  const older = machines.filter((m) => m.older && !m.updating);
  return {
    count: older.length,
    can: older.filter((m) => m.can_update).map((m) => m.id),
    cannot: older.filter((m) => !m.can_update).map(titleOf),
  };
}

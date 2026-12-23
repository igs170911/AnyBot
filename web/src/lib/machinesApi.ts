import type { NeedsReport } from "./api/system";
import { request } from "./request";

/** What a machine reported it can do (FR-mach-6). */
export type MachineCaps = {
  os: string;
  arch: string;
  screen: boolean;
  /** Whether the screen tool works there; missing when it was not checked. */
  screen_state?: {
    ready: boolean;
    code: string;
    params?: Record<string, unknown> | null;
  };
  browser: boolean;
  sandbox: boolean;
  version: string;
  protocol: number;
  /** What it has of the list of what AnyBot needs; missing from an older hand. */
  needs?: NeedsReport;
};

/** The host or a hand, as the pages show it. */
export type Machine = {
  id: number;
  /** How rules and arguments write it: `host`, or the number. */
  ref: string;
  name: string;
  alias: string;
  is_host: boolean;
  online: boolean;
  caps: MachineCaps | null;
  version: string;
  needs_update: boolean;
  /** Runs a version before the host's (FR-set-27). */
  older: boolean;
  /** Can update itself; hands from before #138 need the installer run there. */
  can_update: boolean;
  /** Asked to update and not back yet. */
  updating: boolean;
  last_seen_ms: number | null;
  fingerprint: string;
};

export type MachineList = { machines: Machine[]; host_version: string };

/** A pairing code and the command to run on the other computer (FR-mach-4). */
export type PairCode = { code: string; expires_ms: number; command: string };

/** A browser that signed in (FR-mach-17). */
export type DeviceRow = {
  id: string;
  /** Empty when nobody gave it one. */
  name: string;
  user_agent: string;
  /** Where it was last used from. */
  ip: string;
  created_ms: number;
  last_seen_ms: number;
  current: boolean;
};

/** The machines a conversation can work on and the one it works on now. */
export type ThreadMachines = { current: number; machines: Machine[] };

export const machinesApi = {
  list: () => request<MachineList>("GET", "/machines"),
  pairCode: () => request<PairCode>("POST", "/machines/pair-code", {}),
  edit: (id: number, patch: { name?: string; alias?: string }) =>
    request<Machine>("PATCH", `/machines/${id}`, patch),
  screenRetry: (id: number) =>
    request<Machine>("POST", `/machines/${id}/screen/retry`, {}),
  /** The hands `ids` (none: every hand that can) update to the host's version. */
  update: (ids?: number[]) =>
    request<{ ids: number[] }>("POST", "/machines/update", ids ? { ids } : {}),
  remove: (id: number) => request<{ ok: boolean }>("DELETE", `/machines/${id}`),
  devices: () =>
    request<{ devices: DeviceRow[] }>("GET", "/devices").then((r) => r.devices),
  signOut: (id: string) => request<{ ok: boolean }>("DELETE", `/devices/${id}`),
  signOutAll: () => request<{ ok: boolean }>("POST", "/devices/revoke-all", {}),
  ofThread: (id: number) =>
    request<ThreadMachines>("GET", `/threads/${id}/machine`),
  switchThread: (id: number, machine: number) =>
    request<ThreadMachines>("PUT", `/threads/${id}/machine`, { machine }),
};

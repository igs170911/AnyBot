import { request } from "../request";

export type AuthState = { password_set: boolean; logged_in: boolean };

export type ServerEvent = {
  seq: number;
  at_ms: number;
  kind: string;
  actor: string;
  body: unknown;
  client_id: string | null;
  thread_id: number | null;
  turn_id: number | null;
  bot_id: number | null;
};

/** Where the data folder is and what each part of it takes. */
/** How the database check goes: `result` is `null` before the first one is over. */
export type DbChecked = {
  running: boolean;
  /** `problems` is empty when the database is sound, `null` when it could not be checked. */
  result: { ok: boolean; problems: string[] | null } | null;
};

export type Storage = {
  path: string;
  total: number;
  parts: { id: string; bytes: number }[];
};

/** State of https as `/api/system/https` reports it. */
export type HttpsStatus = {
  enabled: boolean;
  custom: boolean;
  addresses: string[];
  site_expires_ms: number | null;
  root_fingerprint_sha256: string | null;
};

/** How commands are kept in, as `/api/gate/sandbox/status` reports it. */
export type SandboxStatus = {
  engine: "landlock" | "sandbox_exec" | "none";
  available: boolean;
};

/** This run of AnyBot, as `/api/system/runtime` reports it. */
export type Runtime = {
  version: string;
  uptime_secs: number;
  bind: string | null;
  port: number | null;
};

/** One background job, as `/api/system/jobs` lists it (ARCH-8). */
export type JobRow = {
  /** `flow` (a scheduled workflow), `backup`, `update_check`. */
  kind: string;
  ref_id: number;
  /** The workflow's name; empty for the other kinds. */
  name: string;
  next_ms: number | null;
  last_ms: number | null;
  /** Runs in a row that failed. */
  fails: number;
  paused: boolean;
  paused_why: string;
};

/** This computer's own time zone and every one the setting takes (FR-set-14). */
export type TimeZones = { host: string; names: string[] };

/** One thing AnyBot needs, as this computer has it (FR-set-34). */
export type NeedState = {
  id: string;
  state: "ok" | "missing" | "old";
  version?: string;
  at?: string;
};

/** Everything on the list of what AnyBot needs, for one computer. */
export type NeedsReport = { items: NeedState[]; manager?: string };

/** What 「安裝」 did: the command to run by hand, or why it failed. */
export type NeedsInstall = {
  ok: boolean;
  /** The system packages need this computer's password: send it with the next 「安裝」. */
  needs_password?: boolean;
  command: string | null;
  failed: string | null;
  needs: NeedsReport;
};

export const systemApi = {
  /** This computer against the list of what AnyBot needs. */
  needs: () =>
    request<{
      needs: NeedsReport;
      ask_password: boolean;
      /** Size of the Chromium AnyBot can download here; none when this platform has no download. */
      chromium_mb?: number | null;
    }>("GET", "/system/needs"),
  /** Install what is missing; the system packages with this computer's password when given (used once, never kept). */
  installNeeds: (password?: string) =>
    request<NeedsInstall>(
      "POST",
      "/system/needs/install",
      password ? { password } : undefined,
    ),
  /** Download the pinned Chromium, the same download the question card offers. */
  installChromium: () =>
    request<{ needs: NeedsReport }>("POST", "/system/needs/chromium"),
  runtime: () => request<Runtime>("GET", "/system/runtime"),
  jobs: () => request<{ jobs: JobRow[] }>("GET", "/system/jobs"),
  timezones: () => request<TimeZones>("GET", "/system/timezones"),
  /** The server stops and starts itself again (same folder, settings read anew). */
  restart: () => request<{ ok: boolean }>("POST", "/system/restart"),
  /** Only starts SQLite's own check; `dbChecked` says when it is done. */
  dbCheck: () => request<{ running: boolean }>("POST", "/system/db-check"),
  dbChecked: () => request<DbChecked>("GET", "/system/db-check"),
  storage: () => request<Storage>("GET", "/system/storage"),
  /** Whether writes hit a full disk, so the Bots are paused (they start again by themselves). */
  disk: () => request<{ full: boolean }>("GET", "/system/disk"),
  /** Which first-run step is next; `null` when set up. Needs no login. */
  setupStep: () =>
    request<{ step: 1 | 2 | 3 | null }>("GET", "/setup").then((r) => r.step),
  /** Base URLs of the Ollama services found on this machine and its network. */
  ollamaScan: () =>
    request<{ urls: string[] }>("POST", "/setup/ollama-scan").then(
      (r) => r.urls,
    ),
  authState: () => request<AuthState>("GET", "/auth/state"),
  setup: (password: string) =>
    request<{ device_id: string }>("POST", "/auth/setup", { password }),
  login: (password: string) =>
    request<{ device_id: string }>("POST", "/auth/login", { password }),
  logout: () => request<{ ok: boolean }>("POST", "/auth/logout"),
  /** Needs the old password; the other devices are signed out. */
  changePassword: (old: string, next: string) =>
    request<{ devices_logged_out: number }>("POST", "/auth/password", {
      old,
      new: next,
    }),
  eventsTail: () => request<{ seq: number }>("GET", "/events/tail"),
  sandboxStatus: () => request<SandboxStatus>("GET", "/gate/sandbox/status"),
  httpsStatus: () => request<HttpsStatus>("GET", "/system/https"),
  setHttps: (enabled: boolean) =>
    request<HttpsStatus>("PUT", "/system/https", { enabled }),
  uploadCert: (cert_pem: string, key_pem: string) =>
    request<HttpsStatus>("POST", "/system/https/custom", {
      cert_pem,
      key_pem,
    }),
  dropCert: () => request<HttpsStatus>("DELETE", "/system/https/custom"),
  testEvent: (clientId: string, text: string) =>
    request<{ seq: number }>("POST", "/test-event", {
      client_id: clientId,
      text,
    }),
};

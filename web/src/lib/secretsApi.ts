import { request } from "./request";

export type SecretKind =
  | "service_key"
  | "command_key"
  | "login"
  | "card"
  | "contact";

/** The parts of a login or card a list may show; never a password or a number. */
export type SecretMeta = {
  sites?: string[];
  username?: string;
  has_totp?: boolean;
  brand?: string;
  last4?: string;
  expiry?: string;
};

/** A secret as the list shows it: never its value. */
export type Secret = {
  id: number;
  kind: SecretKind;
  name: string;
  env_name: string | null;
  hint: string;
  meta: SecretMeta;
  /** Ids of the Bots that may use it (command keys). */
  bots: number[];
  created_ms: number;
  updated_ms: number;
  last_used: { at_ms: number; by: string; purpose: string } | null;
  /** What holds it; not empty means it cannot be deleted. */
  used_by: string[];
};

export type SecretList = {
  secrets: Secret[];
  /** Why the master key cannot open the secrets; null when it can. */
  locked: string | null;
  recovery_acknowledged: boolean;
};

export type SecretInput = {
  kind: SecretKind;
  name: string;
  env_name?: string;
  hint: string;
  bots: number[];
  /** A service key's or command key's value. */
  value?: string;
  /** The fields of a login, card or contact. */
  fields?: Record<string, unknown>;
};

/** What a CSV import line came to. */
export type ImportRow = {
  line: number;
  name: string;
  site: string;
  username: string;
  status: "ok" | "exists" | "error";
  code: string;
};

/** The value of a secret, after the login password was typed again. */
export type Revealed = {
  value: string | Record<string, string | string[]>;
  totp_code: string | null;
  totp_left: number | null;
};

/** `/api/secrets`: values go in and never come out. */
export const secretsApi = {
  list: () => request<SecretList>("GET", "/secrets"),
  add: (b: SecretInput) => request<{ secret: Secret }>("POST", "/secrets", b),
  change: (id: number, b: Partial<SecretInput>) =>
    request<{ secret: Secret }>("PUT", `/secrets/${id}`, b),
  remove: (id: number) => request<void>("DELETE", `/secrets/${id}`),
  /** The value, if `password` is the login password. */
  reveal: (id: number, password: string) =>
    request<Revealed>("POST", `/secrets/${id}/reveal`, { password }),
  /** List what a CSV would add (`commit` false), or add it. */
  importCsv: (csv: string, commit: boolean) =>
    request<{ rows: ImportRow[]; imported: number }>(
      "POST",
      "/secrets/import",
      {
        csv,
        commit,
      },
    ),
  /** The 24 recovery words; the password is asked once they were confirmed saved. */
  recoveryWords: (password?: string) =>
    request<{ words: string[] }>("POST", "/secrets/recovery/show", {
      password: password ?? "",
    }).then((r) => r.words),
  ackRecovery: () => request<void>("POST", "/secrets/recovery/acknowledge", {}),
  restoreRecovery: (words: string) =>
    request<void>("POST", "/secrets/recovery/restore", { words }),
};

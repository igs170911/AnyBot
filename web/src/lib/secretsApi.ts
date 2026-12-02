import { request } from "./request";

/** A secret as the list shows it: never its value. */
export type Secret = {
  id: number;
  kind: "service_key" | "command_key" | "login" | "card" | "contact";
  name: string;
  env_name: string | null;
  hint: string;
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
  kind: "service_key" | "command_key";
  name: string;
  env_name?: string;
  hint: string;
  bots: number[];
  value: string;
};

/** `/api/secrets`: values go in and never come out. */
export const secretsApi = {
  list: () => request<SecretList>("GET", "/secrets"),
  add: (b: SecretInput) => request<{ secret: Secret }>("POST", "/secrets", b),
  change: (id: number, b: Partial<SecretInput>) =>
    request<{ secret: Secret }>("PUT", `/secrets/${id}`, b),
  remove: (id: number) => request<void>("DELETE", `/secrets/${id}`),
  /** The 24 recovery words; the password is asked once they were confirmed saved. */
  recoveryWords: (password?: string) =>
    request<{ words: string[] }>("POST", "/secrets/recovery/show", {
      password: password ?? "",
    }).then((r) => r.words),
  ackRecovery: () => request<void>("POST", "/secrets/recovery/acknowledge", {}),
  restoreRecovery: (words: string) =>
    request<void>("POST", "/secrets/recovery/restore", { words }),
};

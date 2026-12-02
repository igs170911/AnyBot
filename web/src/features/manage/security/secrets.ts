import { type Key, t } from "../../../i18n";
import type { Secret } from "../../../lib/secretsApi";

export type Tab = "all" | "service_key" | "command_key";

/** The tabs of the list, in the current language. */
export function tabs(): { value: Tab; label: string }[] {
  return [
    { value: "all", label: t("security.tabs.all") },
    { value: "service_key", label: t("security.tabs.service_key") },
    { value: "command_key", label: t("security.tabs.command_key") },
  ];
}

const KINDS = ["service_key", "command_key", "login", "card", "contact"];

/** The name of a kind of secret; an unknown kind is shown as it is. */
export function kindLabel(kind: string): string {
  return KINDS.includes(kind) ? t(`security.kind.${kind}` as Key) : kind;
}

/** The secrets of a tab whose name, hint or variable contains the search text. */
export function filterSecrets(
  list: Secret[],
  tab: Tab,
  query: string,
): Secret[] {
  const q = query.trim().toLowerCase();
  return list.filter((s) => {
    if (tab !== "all" && s.kind !== tab) return false;
    if (!q) return true;
    return [s.name, s.hint, s.env_name ?? ""].some((x) =>
      x.toLowerCase().includes(q),
    );
  });
}

/** "3 分鐘前", "2 小時前", "5 天前"; "剛剛" under a minute. */
export function ago(atMs: number, nowMs: number = Date.now()): string {
  const min = Math.max(0, Math.floor((nowMs - atMs) / 60_000));
  if (min < 1) return t("security.ago.now");
  if (min < 60) return t("security.ago.min", { n: min });
  if (min < 24 * 60) return t("security.ago.hour", { n: Math.floor(min / 60) });
  return t("security.ago.day", { n: Math.floor(min / (24 * 60)) });
}

/** "最近使用：甲、3 分鐘前、gh pr list", or that it was never used. */
export function lastUsedText(s: Secret, nowMs: number = Date.now()): string {
  if (!s.last_used) return t("security.neverUsed");
  const { by, at_ms, purpose } = s.last_used;
  return [by, ago(at_ms, nowMs), purpose]
    .filter(Boolean)
    .join(t("security.join"));
}

export type Draft = {
  kind: "service_key" | "command_key";
  name: string;
  env_name: string;
  value: string;
  hint: string;
  bots: number[];
};

const ENV = /^[A-Za-z_][A-Za-z0-9_]*$/;

/** What is wrong with a draft, or "" when it can be saved. */
export function draftProblem(d: Draft, editing: boolean): string {
  const name = d.name.trim();
  if (!name) return t("security.problem.nameEmpty");
  if (/[{}]/.test(name)) return t("security.problem.nameBraces");
  if (d.kind === "command_key" && !ENV.test(d.env_name))
    return t("security.problem.envName");
  if (!editing && !d.value) return t("security.problem.valueEmpty");
  return "";
}

/** Add or remove a Bot id from a list, keeping it sorted. */
export function toggleBot(ids: number[], id: number): number[] {
  return ids.includes(id)
    ? ids.filter((x) => x !== id)
    : [...ids, id].sort((a, b) => a - b);
}

/** "2026/12/02" in the browser's time zone. */
export function dateText(ms: number): string {
  const d = new Date(ms);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}/${p(d.getMonth() + 1)}/${p(d.getDate())}`;
}

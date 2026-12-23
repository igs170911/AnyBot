import { type Key, t } from "../../../i18n";
import { codeOf } from "../../../lib/codedText";
import type { Secret, SecretKind } from "../../../lib/secretsApi";
import { type FieldDrafts, fieldsProblem, isFieldKind } from "./fields";

export type Tab = "all" | SecretKind;

/** The tabs of the list, in the current language. */
export function tabs(): { value: Tab; label: string }[] {
  return [
    { value: "all", label: t("security.tabs.all") },
    { value: "service_key", label: t("security.tabs.service_key") },
    { value: "login", label: t("security.tabs.login") },
    { value: "card", label: t("security.tabs.card") },
    { value: "contact", label: t("security.tabs.contact") },
    { value: "command_key", label: t("security.tabs.command_key") },
  ];
}

const KINDS = ["service_key", "command_key", "login", "card", "contact"];

/** The name of a kind of secret; an unknown kind is shown as it is. */
export function kindLabel(kind: string): string {
  return KINDS.includes(kind) ? t(`security.kind.${kind}` as Key) : kind;
}

const SYSTEM = ["used_by_https", "used_by_push"];

/** A key AnyBot made for itself (its certificate, its push messages): not one of the person's secrets. */
export function isSystemKey(s: Secret): boolean {
  return s.used_by.some((by) => SYSTEM.includes(codeOf(by) ?? ""));
}

/** The words of a secret a search looks in (never a value). */
function searchable(s: Secret): string[] {
  const m = s.meta;
  return [
    s.name,
    s.hint,
    s.env_name ?? "",
    m.username ?? "",
    m.brand ?? "",
    m.last4 ?? "",
    ...(m.sites ?? []),
  ];
}

/** The secrets of a tab whose name, hint, variable, site or user name contains the search text. */
export function filterSecrets(
  list: Secret[],
  tab: Tab,
  query: string,
): Secret[] {
  const q = query.trim().toLowerCase();
  return list.filter((s) => {
    if (tab !== "all" && s.kind !== tab) return false;
    if (!q) return true;
    return searchable(s).some((x) => x.toLowerCase().includes(q));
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
  kind: SecretKind;
  name: string;
  env_name: string;
  value: string;
  hint: string;
  bots: number[];
};

const ENV = /^[A-Za-z_][A-Za-z0-9_]*$/;

/** What is wrong with a draft, or "" when it can be saved. */
export function draftProblem(
  d: Draft,
  editing: boolean,
  fields?: FieldDrafts,
): string {
  const name = d.name.trim();
  if (!name) return t("security.problem.nameEmpty");
  if (/[{}]/.test(name)) return t("security.problem.nameBraces");
  if (isFieldKind(d.kind) && fields)
    return fieldsProblem(d.kind, fields, editing);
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

import type { Secret } from "../../../lib/secretsApi";

export type Tab = "all" | "service_key" | "command_key";

export const TABS: { value: Tab; label: string }[] = [
  { value: "all", label: "全部" },
  { value: "service_key", label: "服務金鑰" },
  { value: "command_key", label: "指令密鑰" },
];

export const KIND_LABEL: Record<string, string> = {
  service_key: "服務金鑰",
  command_key: "指令密鑰",
  login: "登入",
  card: "卡片",
  contact: "聯絡資訊",
};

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
    return [s.name, s.hint, s.env_name ?? ""].some((t) =>
      t.toLowerCase().includes(q),
    );
  });
}

/** "3 分鐘前", "2 小時前", "5 天前"; "剛剛" under a minute. */
export function ago(atMs: number, nowMs: number = Date.now()): string {
  const min = Math.max(0, Math.floor((nowMs - atMs) / 60_000));
  if (min < 1) return "剛剛";
  if (min < 60) return `${min} 分鐘前`;
  if (min < 24 * 60) return `${Math.floor(min / 60)} 小時前`;
  return `${Math.floor(min / (24 * 60))} 天前`;
}

/** "最近使用：甲、3 分鐘前、gh pr list", or that it was never used. */
export function lastUsedText(s: Secret, nowMs: number = Date.now()): string {
  if (!s.last_used) return "還沒用過";
  const { by, at_ms, purpose } = s.last_used;
  return [by, ago(at_ms, nowMs), purpose].filter(Boolean).join("、");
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
  if (!name) return "名稱不能留空";
  if (/[{}]/.test(name)) return "名稱不能有大括號";
  if (d.kind === "command_key" && !ENV.test(d.env_name))
    return "環境變數名稱只能用英文字母、數字和底線，不能以數字開頭";
  if (!editing && !d.value) return "值不能留空";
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

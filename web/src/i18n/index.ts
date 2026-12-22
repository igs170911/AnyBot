/**
 * Every string shown on screen comes from here: `t("tips.replyTitle")`,
 * `t("tips.step", { n: 1, total: 2 })`. A wrong key does not compile.
 * The language is the device setting `appearance.language` (FR-set-13).
 */
import { useSyncExternalStore } from "react";
import { en } from "./en";
import { type Messages, zhTW } from "./zh-TW";

export type Lang = "zh-TW" | "en";
const TABLES: Record<Lang, Messages> = { "zh-TW": zhTW, en };

/** "a.b.c" for every leaf of the message tree. */
type Leaves<T, P extends string = ""> = {
  [K in keyof T & string]: T[K] extends string
    ? `${P}${K}`
    : Leaves<T[K], `${P}${K}.`>;
}[keyof T & string];
export type Key = Leaves<Messages>;

let lang: Lang = "zh-TW";
const listeners = new Set<() => void>();

export function setLang(next: string) {
  const l: Lang = next === "en" ? "en" : "zh-TW";
  if (l === lang) return;
  lang = l;
  document.documentElement.lang = l === "en" ? "en" : "zh-Hant";
  for (const f of listeners) f();
}

export function getLang(): Lang {
  return lang;
}

function lookup(table: Messages, key: string): string | undefined {
  let node: unknown = table;
  for (const part of key.split(".")) {
    if (typeof node !== "object" || node === null) return undefined;
    node = (node as Record<string, unknown>)[part];
  }
  return typeof node === "string" ? node : undefined;
}

/** The text for `key` in the current language, with `{name}` filled in. */
export function t(key: Key, params?: Record<string, string | number>): string {
  const raw = lookup(TABLES[lang], key) ?? lookup(zhTW, key) ?? key;
  if (!params) return raw;
  return raw.replace(/\{(\w+)\}/g, (m, name: string) =>
    name in params ? String(params[name]) : m,
  );
}

/** Whether there is a text for a key made from data, like the key of a market entry. */
export const hasKey = (key: string): key is Key =>
  lookup(zhTW, key) !== undefined;

/** Re-render when the language changes; returns `t` for convenience. */
export function useT(): typeof t {
  useSyncExternalStore(
    (f) => {
      listeners.add(f);
      return () => listeners.delete(f);
    },
    () => lang,
  );
  return t;
}

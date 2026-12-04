/** Words for the permission gate's data: rules, notes, machines, error codes. */

import type { Key } from "../i18n";
import { t } from "../i18n";
import { zhTW } from "../i18n/zh-TW";
import type { GateRule } from "./gateApi";
import { machineName } from "./useMachines";

const WORKDIR = "{workdir}";

/** A rule target as it is shown and edited: `{workdir}` becomes the localized token. */
export function targetShown(target: string): string {
  return target.split(WORKDIR).join(t("gate.workdir"));
}

/** The reverse, for saving; both spellings are accepted. */
export function targetStored(text: string): string {
  return text
    .split(t("gate.workdir"))
    .join(WORKDIR)
    .split(zhTW.gate.workdir)
    .join(WORKDIR)
    .trim();
}

const CATEGORIES = [
  "file",
  "command",
  "browser",
  "screen",
  "mcp",
  "attachment",
  "secret",
  "tool",
  "bot",
] as const;
const ACTIONS: Record<string, string[]> = {
  file: ["read", "write", "delete"],
  command: ["run"],
  browser: [
    "open",
    "read",
    "click",
    "type",
    "upload",
    "download",
    "eval",
    "submit",
  ],
  screen: ["look", "operate"],
  mcp: ["call"],
  attachment: ["upload"],
  secret: ["list", "fill"],
  tool: ["run"],
  bot: ["ask"],
};

export const categories = (): readonly string[] => CATEGORIES;
export const actionsOf = (category: string): string[] =>
  ACTIONS[category] ?? [];

export function categoryText(c: string): string {
  return (CATEGORIES as readonly string[]).includes(c)
    ? t(`gate.category.${c}` as Key)
    : c;
}

export function actionText(a: string): string {
  if (a === "*") return t("gate.action.any");
  return Object.values(ACTIONS).some((l) => l.includes(a))
    ? t(`gate.action.${a}` as Key)
    : a;
}

/** 「檔案・讀」 */
export function whatText(category: string, action: string): string {
  return `${categoryText(category)}${t("common.dot")}${actionText(action)}`;
}

export function resultText(r: string): string {
  return r === "block" || r === "ask" || r === "allow"
    ? t(`gate.result.${r}`)
    : r;
}

export function machineText(m: string): string {
  if (m === "*") return t("gate.machine.all");
  if (m === "host") return t("gate.machine.host");
  return machineName(m);
}

/** A note is text, or `@code` for one of the built-in notes. */
export function noteText(note: string): string {
  if (!note.startsWith("@")) return note;
  const key = `gate.note.${note.slice(1)}`;
  const text = t(key as Key);
  return text === key ? note : text;
}

/** One line naming a rule: 「檔案・讀 ~/.ssh/**」. */
export function ruleName(r: Pick<GateRule, "category" | "action" | "target">) {
  return `${whatText(r.category, r.action)} ${targetShown(r.target)}`;
}

export function unreadableText(code: string | null): string {
  const key = `gate.unreadable.${code}`;
  const text = t(key as Key);
  return text === key ? String(code) : text;
}

/** Minutes left until `deadline` (rounded up, at least 1). */
export function minutesLeft(deadlineMs: number, nowMs: number): number {
  return Math.max(1, Math.ceil((deadlineMs - nowMs) / 60000));
}

/**
 * The words of an error from the server: `gate:code` or
 * `gate:attachment_blocked:<rule>`; anything else is shown as it came.
 */
export function gateError(message: string): string {
  if (!message.startsWith("gate:")) return message;
  const [code, ...rest] = message.slice(5).split(":");
  const key = `gate.error.${code}`;
  const text = t(key as Key, { rule: rest.join(":"), text: message });
  return text === key ? t("gate.error.unknown", { text: message }) : text;
}

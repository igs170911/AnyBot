import { type Key, t } from "../i18n";
import type { Change } from "../lib/api";

const SHORT = 60;

/** 權限: what the settings page calls each choice. */
const MODES: Record<string, Key> = {
  ask_all: "ui.ability.askAll",
  rules: "ui.ability.rules",
  allow_all: "ui.ability.allowAll",
};

/** A value as one short line for the list: text cut off, booleans on/off, none as 預設. */
export function valueText(v: unknown, key = ""): string {
  if (v === null || v === undefined) return t("ui.history.none");
  if (Array.isArray(v))
    return v.map((x) => valueText(x)).join(", ") || t("ui.history.none");
  if (typeof v === "boolean")
    return v ? t("ui.history.on") : t("ui.history.off");
  if (typeof v === "object") return t("ui.history.face");
  const s = String(v).replace(/\s+/g, " ").trim();
  if (s === "") return t("ui.history.empty");
  const word = key === "bot.permission_mode" ? MODES[s] : undefined;
  if (word) return t(word);
  return s.length > SHORT ? `${s.slice(0, SHORT)}…` : s;
}

/** What the change was about: the setting's name, or 名字／簡介／指示／臉／模型. */
export function whatText(c: Change): string {
  if (c.kind === "setting") return c.label ?? c.key;
  if (c.kind === "models") return t("ui.history.models");
  switch (c.key) {
    case "name":
      return t("ui.history.name");
    case "description":
      return t("ui.history.description");
    case "instructions":
      return t("ui.history.instructions");
    default:
      return t("ui.history.face");
  }
}

/** Who: you (a device), the Bot itself, or an import. */
export function whoText(actor: string): string {
  if (actor.startsWith("bot")) return t("ui.history.byBot");
  if (actor === "import") return t("ui.history.byImport");
  return t("ui.history.byYou");
}

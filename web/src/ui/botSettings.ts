import { useCallback, useEffect, useState } from "react";
import { t } from "../i18n";
import { api, type BotSettings } from "../lib/api";
import { touchesBot, useSettingSync } from "../lib/settingSync";
import { saving } from "./toastStore";

export type Kind =
  | { type: "int"; min: number; max: number }
  | { type: "text"; placeholder: string }
  | { type: "area" }
  | { type: "bool" };

/** The rows of the 進階 card, in order. */
export const ADVANCED: {
  key: string;
  label: string;
  /** What it does, in one line. */
  hint: string;
  kind: Kind;
}[] = [
  {
    key: "bot.max_steps",
    get label() {
      return t("ui.advanced.maxSteps");
    },
    get hint() {
      return t("ui.advanced.maxStepsSay");
    },
    kind: { type: "int", min: 1, max: 100000 },
  },
  {
    key: "bot.work_dir",
    get label() {
      return t("files.workDir");
    },
    get hint() {
      return t("ui.advanced.workDirSay");
    },
    kind: { type: "text", placeholder: "~/AnyBot/…" },
  },
  {
    key: "bot.memory.curate",
    get label() {
      return t("ui.advanced.memoryCurate");
    },
    get hint() {
      return t("ui.advanced.memoryCurateSay");
    },
    kind: { type: "bool" },
  },
  {
    key: "bot.browser.post_check",
    get label() {
      return t("ui.advanced.postCheck");
    },
    get hint() {
      return t("ui.advanced.postCheckSay");
    },
    kind: { type: "bool" },
  },
  {
    key: "bot.browser.post_rules",
    get label() {
      return t("ui.advanced.postRules");
    },
    get hint() {
      return t("ui.advanced.postRulesSay");
    },
    kind: { type: "area" },
  },
];

type Call = () => Promise<{ value: unknown; source: string }>;

/** The settings of one Bot, or of `default` (shared by all Bots). */
export function useBotSettings(who: string) {
  const [settings, setSettings] = useState<BotSettings | null>(null);
  const [error, setError] = useState("");

  const load = useCallback(() => {
    setError("");
    api
      .botSettings(who)
      .then((s) => {
        setSettings(s);
        setError("");
      })
      .catch(() => setError(t("ui.advanced.loadFailed")));
  }, [who]);
  useEffect(load, [load]);
  // changed in another tab or by another device
  useSettingSync((c) => touchesBot(c, who), load);

  const apply = useCallback(async (key: string, call: Call, what?: string) => {
    const next = await saving(call, what);
    if (next) setSettings((s) => (s ? { ...s, [key]: next } : s));
  }, []);

  const set = useCallback(
    (key: string, value: unknown, what?: string) =>
      apply(key, () => api.putBotSetting(who, key, value), what),
    [apply, who],
  );
  const reset = useCallback(
    (key: string) => apply(key, () => api.resetBotSetting(who, key)),
    [apply, who],
  );
  return { settings, error, set, reset, reload: load };
}

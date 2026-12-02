import { useCallback, useEffect, useState } from "react";
import { t } from "../i18n";
import { api, type BotSettings } from "../lib/api";
import { touchesBot, useSettingSync } from "../lib/settingSync";
import { saving } from "./toastStore";

export type Kind =
  | { type: "bool" }
  | { type: "int"; min: number; max: number }
  | { type: "choice"; options: { value: string; label: string }[] }
  | { type: "text"; placeholder?: string };

/** The rows of the 進階 card, in order. */
export const ADVANCED: { key: string; label: string; kind: Kind }[] = [
  {
    key: "bot.max_steps",
    get label() {
      return t("ui.advanced.maxSteps");
    },
    kind: { type: "int", min: 1, max: 100000 },
  },
  {
    key: "bot.max_threads",
    get label() {
      return t("ui.advanced.maxThreads");
    },
    kind: { type: "int", min: 1, max: 10 },
  },
  {
    key: "bot.stuck_action",
    get label() {
      return t("ui.advanced.stuck");
    },
    kind: {
      type: "choice",
      options: [
        {
          value: "ask",
          get label() {
            return t("ui.advanced.ask");
          },
        },
        {
          value: "switch",
          get label() {
            return t("ui.advanced.switch");
          },
        },
        {
          value: "stop",
          get label() {
            return t("ui.advanced.stop");
          },
        },
      ],
    },
  },
  {
    key: "bot.work_dir",
    get label() {
      return t("files.workDir");
    },
    kind: { type: "text", placeholder: "~/AnyBot/…" },
  },
  {
    key: "bot.summary_model",
    get label() {
      return t("ui.advanced.summaryModel");
    },
    kind: { type: "text" },
  },
  {
    key: "bot.memory_curate",
    get label() {
      return t("ui.advanced.memory");
    },
    kind: { type: "bool" },
  },
  {
    key: "bot.post_check",
    get label() {
      return t("ui.advanced.postCheck");
    },
    kind: { type: "bool" },
  },
];

type Call = () => Promise<{ value: unknown; source: string }>;

/** The settings of one Bot, or of `default` (shared by all Bots). */
export function useBotSettings(who: string) {
  const [settings, setSettings] = useState<BotSettings | null>(null);
  const [error, setError] = useState("");

  const load = useCallback(() => {
    api
      .botSettings(who)
      .then(setSettings)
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
  return { settings, error, set, reset };
}

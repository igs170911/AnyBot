import { useCallback, useEffect, useState } from "react";
import { t } from "../i18n";
import { api, type BotSettings } from "../lib/api";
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
    label: "步數上限",
    kind: { type: "int", min: 1, max: 100000 },
  },
  {
    key: "bot.max_threads",
    label: "同時對話數",
    kind: { type: "int", min: 1, max: 10 },
  },
  {
    key: "bot.stuck_action",
    label: "卡住時",
    kind: {
      type: "choice",
      options: [
        { value: "ask", label: "問我" },
        { value: "switch", label: "換備援" },
        { value: "stop", label: "停下" },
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
  { key: "bot.summary_model", label: "摘要模型", kind: { type: "text" } },
  { key: "bot.memory_curate", label: "整理記憶", kind: { type: "bool" } },
  { key: "bot.post_check", label: "事後檢查", kind: { type: "bool" } },
];

type Call = () => Promise<{ value: unknown; source: string }>;

/** The settings of one Bot, or of `default` (shared by all Bots). */
export function useBotSettings(who: string) {
  const [settings, setSettings] = useState<BotSettings | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    api
      .botSettings(who)
      .then(setSettings)
      .catch(() => setError("讀不到設定"));
  }, [who]);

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

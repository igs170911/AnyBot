import { type Key, t } from "../../../i18n";

const KEYS: Record<string, Key> = {
  builtin: "skills.sources.builtin",
  market: "skills.sources.market",
  github: "skills.sources.github",
  upload: "skills.sources.upload",
  bot: "skills.sources.bot",
  manual: "skills.sources.manual",
};

/** Where a skill came from, in words. */
export function sourceLabel(source: string): string {
  const key = KEYS[source];
  return key ? t(key) : source;
}

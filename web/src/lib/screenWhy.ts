import { t } from "../i18n";

/** Why the screen tool is not ready, in words (FR-scr-24). */
export function screenWhy(
  code: string,
  params?: Record<string, unknown> | null,
) {
  const key = `machines.screenWhy.${code}` as Parameters<typeof t>[0];
  const text = t(key, (params ?? {}) as Record<string, string>);
  return text === key ? code : text;
}

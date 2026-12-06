import { t } from "../i18n";

/** Why the screen tool is not ready, in words (FR-scr-24). */
export function screenWhy(
  code: string,
  params?: Record<string, unknown> | null,
) {
  const key = `machines.screenWhy.${code}` as Parameters<typeof t>[0];
  const given = (params ?? {}) as Record<string, string>;
  // a Mac names the app whose switches to turn on; a program started outside an app has none
  const filled =
    code === "mac_permission" && !given.app
      ? { ...given, app: t("machines.screenWhyApp") }
      : given;
  const text = t(key, filled);
  return text === key ? code : text;
}

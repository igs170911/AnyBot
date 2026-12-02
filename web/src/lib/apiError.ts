/** Turns an error answer of the server into text in the current language. */
import { t } from "../i18n";
import { zhTW } from "../i18n/zh-TW";
import { codedText } from "./codedText";

type Params = Record<string, string | number>;

/** The text for a failed response: its `code` translated, else the server's own text. */
export function errorText(status: number, data: unknown): string {
  if (typeof data === "object" && data !== null) {
    const d = data as { error?: unknown; code?: unknown; params?: unknown };
    if (typeof d.code === "string" && d.code in zhTW.err) {
      const raw =
        typeof d.params === "object" && d.params !== null
          ? (d.params as Params)
          : undefined;
      // a parameter may itself be coded (a nested reason)
      const params = raw
        ? Object.fromEntries(
            Object.entries(raw).map(([k, v]) => [
              k,
              typeof v === "string" ? codedText(v) : v,
            ]),
          )
        : undefined;
      return t(`err.${d.code}` as Parameters<typeof t>[0], params);
    }
    if ("error" in d) return String(d.error);
  }
  return t("err.http", { status });
}

/** The text when the server cannot be reached at all. */
export function offlineText(): string {
  return t("err.offline");
}

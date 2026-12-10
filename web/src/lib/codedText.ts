/** Text the server wrote as a code plus parameters (`@i18n:{"code":…,"params":…}`). */
import { t } from "../i18n";
import { zhTW } from "../i18n/zh-TW";

const PREFIX = "@i18n:";

type Params = Record<string, string | number>;

/** The text in the current language; ordinary text (and rows written before codes) stays as it is. */
export function codedText(text: string | null | undefined): string {
  if (!text) return "";
  if (!text.startsWith(PREFIX)) return text;
  try {
    const v = JSON.parse(text.slice(PREFIX.length)) as {
      code?: unknown;
      params?: Record<string, unknown>;
    };
    if (typeof v.code !== "string" || !(v.code in zhTW.err)) return text;
    const params: Params = {};
    for (const [k, p] of Object.entries(v.params ?? {})) {
      params[k] = typeof p === "number" ? p : codedText(String(p));
    }
    return t(`err.${v.code}` as Parameters<typeof t>[0], params);
  } catch {
    return text;
  }
}

/** The code of a coded text, or `null` for ordinary text. */
export function codeOf(text: string): string | null {
  if (!text.startsWith(PREFIX)) return null;
  try {
    const v = JSON.parse(text.slice(PREFIX.length)) as { code?: unknown };
    return typeof v.code === "string" ? v.code : null;
  } catch {
    return null;
  }
}

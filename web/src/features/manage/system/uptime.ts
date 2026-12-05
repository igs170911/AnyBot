import { t } from "../../../i18n";

/** How long AnyBot has run, in the largest two units that matter. */
export function uptimeText(secs: number): string {
  const m = Math.floor(secs / 60);
  const h = Math.floor(m / 60);
  const d = Math.floor(h / 24);
  if (d > 0) return t("system.diag.days", { d, h: h % 24 });
  if (h > 0) return t("system.diag.hours", { h, m: m % 60 });
  if (m > 0) return t("system.diag.minutes", { m });
  return t("system.diag.justNow");
}

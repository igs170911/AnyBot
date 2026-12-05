import { t } from "../../../i18n";

const pad = (n: number) => String(n).padStart(2, "0");

function dayStart(d: Date): number {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
}

/**
 * When a backup was made, the way the restore list says it: 「今天 04:00」,
 * 「昨天 04:00」, 「11/29 04:00」, and a week's one 「11/24（週）」.
 */
export function whenText(
  ms: number,
  weekly: boolean,
  now = Date.now(),
): string {
  const at = new Date(ms);
  const time = `${pad(at.getHours())}:${pad(at.getMinutes())}`;
  const m = at.getMonth() + 1;
  const d = at.getDate();
  if (weekly) return t("backup.week", { m, d });
  const days = Math.round(
    (dayStart(new Date(now)) - dayStart(at)) / 86_400_000,
  );
  if (days === 0) return t("backup.today", { time });
  if (days === 1) return t("backup.yesterday", { time });
  return t("backup.day", { m, d, time });
}

import type { Key } from "../../i18n";
import { addDays, dayOf, span, type View } from "./dates";

type T = (key: Key, params?: Record<string, string | number>) => string;

/** The words beside 「‹ 今天 ›」: 「12 月 14 日 – 20 日」「2026 年 12 月」「12 月 18 日 星期四」. */
export function rangeText(view: View, at: number, t: T): string {
  const d = new Date(at);
  if (view === "month")
    return t("schedule.rangeMonth", {
      y: d.getFullYear(),
      m: d.getMonth() + 1,
    });
  if (view === "day")
    return t("schedule.rangeDay", {
      m: d.getMonth() + 1,
      d: d.getDate(),
      w: t(`schedule.wd.${dayOf(at)}`),
    });
  const { from } = span("week", at);
  const a = new Date(from);
  const b = new Date(addDays(from, 6));
  const p = {
    m1: a.getMonth() + 1,
    d1: a.getDate(),
    m2: b.getMonth() + 1,
    d2: b.getDate(),
  };
  return a.getMonth() === b.getMonth()
    ? t("schedule.rangeWeek", p)
    : t("schedule.rangeWeekCross", p);
}

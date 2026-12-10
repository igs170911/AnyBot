import { describe, expect, it } from "vitest";
import { t } from "../i18n";
import type { Rule } from "./api/schedule";
import { formOf, newRuleForm, nextText, ruleOf } from "./scheduleRule";

// Tuesday 2026-12-15 10:00, local time
const NOW = new Date(2026, 11, 15, 10, 0).getTime();

describe("a rule back in the form", () => {
  // FR-sch-2
  it("comes back as the same rule for every kind the form can make", () => {
    const rules: Rule[] = [
      { freq: "once", date: "2026-12-18", time: "08:00" },
      { freq: "days", time: "07:30" },
      { freq: "weeks", days: ["mo", "th"], time: "09:00" },
      { freq: "months", day: 31, time: "09:00" },
      { freq: "minutes", every: 30 },
      { freq: "hours", every: 2, time: "00:15" },
      { freq: "days", every: 3, time: "06:00" },
      { freq: "weeks", days: ["mo", "tu", "we", "th", "fr"], time: "09:00" },
      { freq: "weeks", every: 2, days: ["fr"], time: "17:00" },
      { freq: "months", nth: { week: 2, day: "th" }, time: "09:00" },
      { freq: "months", nth: { week: -1, day: "fr" }, time: "18:00" },
      { freq: "months", every: 2, day: 5, time: "09:00" },
      { freq: "years", month: 2, day: 29, time: "09:00" },
    ];
    for (const r of rules) expect(ruleOf(formOf(r, NOW))).toEqual(r);
  });

  it("starts weekly on today at 09:00; the next time reads like the form", () => {
    expect(ruleOf(newRuleForm(NOW))).toEqual({
      freq: "weeks",
      days: ["tu"],
      time: "09:00",
    });
    expect(nextText(new Date(2026, 11, 17, 9).getTime(), t)).toBe(
      "12/17（四）09:00",
    );
  });

  // FR-sch-2
  it("keeps the nth weekday of a month when another field is edited", () => {
    const rule: Rule = {
      freq: "months",
      nth: { week: -1, day: "fr" },
      time: "09:00",
    };
    const edited = ruleOf({ ...formOf(rule, NOW), time: "10:30" });
    expect(edited).toEqual({ ...rule, time: "10:30" });
    const day = ruleOf({ ...formOf(rule, NOW), monthBy: "day", monthDay: 3 });
    expect(day).toEqual({ freq: "months", day: 3, time: "09:00" });
  });
});

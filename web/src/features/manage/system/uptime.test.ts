import { describe, expect, it } from "vitest";
import { t } from "../../../i18n";
import { uptimeText } from "./uptime";

describe("uptimeText", () => {
  it("keeps_the_two_largest_units", () => {
    expect(uptimeText(5)).toBe(t("system.diag.justNow"));
    expect(uptimeText(125)).toBe(t("system.diag.minutes", { m: 2 }));
    expect(uptimeText(3 * 3600 + 7 * 60)).toBe(
      t("system.diag.hours", { h: 3, m: 7 }),
    );
    expect(uptimeText(2 * 86400 + 5 * 3600)).toBe(
      t("system.diag.days", { d: 2, h: 5 }),
    );
  });
});

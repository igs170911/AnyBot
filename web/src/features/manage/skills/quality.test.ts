import { describe, expect, it } from "vitest";
import { t } from "../../../i18n";
import { outcomeBadge, rateText } from "./quality";

describe("skill quality helpers", () => {
  it("formats_success_rate_only_when_settled_runs_exist", () => {
    expect(rateText(undefined)).toBe(false);
    expect(
      rateText({
        ok: 0,
        failed: 0,
        stopped: 2,
        current_ok: 0,
        current_failed: 0,
        fail_streak: 0,
        needs_attention: false,
      }),
    ).toBe(false);
    expect(
      rateText({
        ok: 4,
        failed: 1,
        stopped: 1,
        current_ok: 2,
        current_failed: 0,
        fail_streak: 0,
        needs_attention: false,
      }),
    ).toBe(t("skills.quality.rate", { pct: 80, ok: 4, total: 5 }));
  });

  it("maps_settled_outcomes_to_status_pills", () => {
    expect(outcomeBadge("verified")).toEqual({
      status: "ok",
      label: t("skills.outcome.ok"),
    });
    expect(outcomeBadge("done").status).toBe("ok");
    expect(outcomeBadge("failed").status).toBe("error");
    expect(outcomeBadge("partial").status).toBe("error");
    expect(outcomeBadge("stopped").status).toBe("untested");
    expect(outcomeBadge(null).status).toBe("running");
  });
});

import { describe, expect, it } from "vitest";
import { exportHref, filterQuery, NO_FILTERS } from "./TaskFilters";

describe("task filters", () => {
  it("the_export_link_carries_the_same_filters_as_the_list", () => {
    const f = { ...NO_FILTERS, bot: 3, status: "failed", q: "  zebra " };
    expect(filterQuery(f, 0)).toMatchObject({
      bot: 3,
      status: "failed",
      q: "zebra",
    });
    expect(exportHref(f, 0)).toBe(
      "/api/tasks/export?bot=3&status=failed&q=zebra",
    );
  });

  it("an_unfiltered_export_still_names_the_status", () => {
    expect(exportHref(NO_FILTERS, 0)).toBe("/api/tasks/export?status=all");
  });
});

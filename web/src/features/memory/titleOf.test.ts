import { describe, expect, it } from "vitest";
import { titleOf } from "./titleOf";

describe("titleOf", () => {
  it("takes_the_first_line", () => {
    expect(titleOf("  王小明的電話\n0988-111-222")).toBe("王小明的電話");
  });

  it("cuts_at_forty_characters", () => {
    expect(titleOf("字".repeat(60))).toHaveLength(40);
    expect(titleOf("")).toBe("");
  });
});

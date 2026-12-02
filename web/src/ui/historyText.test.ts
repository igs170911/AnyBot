import { describe, expect, it } from "vitest";
import { valueText, whoText } from "./historyText";

describe("historyText", () => {
  it("change_values_are_one_short_line", () => {
    expect(valueText(null)).toBe("預設");
    expect(valueText(true)).toBe("開");
    expect(valueText("  a\n b ")).toBe("a b");
    expect(valueText("x".repeat(80))).toHaveLength(61);
    expect(valueText(["a · m", "b · n"])).toBe("a · m, b · n");
    expect(whoText("device:abc")).toBe("你");
    expect(whoText("import")).toBe("匯入");
  });
});

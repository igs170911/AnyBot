import { describe, expect, it } from "vitest";
import { t } from "../i18n";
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

  it("a_mode_is_called_what_its_button_is_called", () => {
    const mode = (v: string) => valueText(v, "bot.permission_mode");
    expect(mode("ask_all")).toBe(t("ui.ability.askAll"));
    expect(mode("rules")).toBe(t("ui.ability.rules"));
    expect(mode("allow_all")).toBe(t("ui.ability.allowAll"));
    // the same word typed by hand somewhere else stays what it is
    expect(valueText("rules", "bot.note")).toBe("rules");
  });
});

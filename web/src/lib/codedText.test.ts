import { afterEach, describe, expect, it } from "vitest";
import { setLang } from "../i18n";
import { codedText } from "./codedText";

const coded = (code: string, params: Record<string, string> = {}) =>
  `@i18n:${JSON.stringify({ code, params })}`;

describe("codedText", () => {
  afterEach(() => setLang("zh-TW"));

  it("translates_a_code_with_nested_parameters_in_both_languages", () => {
    const text = coded("plan_week_scoped", { part: coded("plan_part") });
    expect(codedText(text)).toBe("本週 · 部分");
    setLang("en");
    expect(codedText(text)).toBe("This week · partial");
  });

  it("leaves_plain_and_unknown_text_alone", () => {
    expect(codedText("5 小時")).toBe("5 小時");
    expect(codedText(coded("no_such_code"))).toBe(coded("no_such_code"));
    expect(codedText(null)).toBe("");
  });
});

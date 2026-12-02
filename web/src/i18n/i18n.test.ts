import { afterEach, describe, expect, it } from "vitest";
import { en } from "./en";
import { setLang, t } from "./index";
import { zhTW } from "./zh-TW";

afterEach(() => setLang("zh-TW"));

function keys(o: object, p = ""): string[] {
  return Object.entries(o).flatMap(([k, v]) =>
    typeof v === "string" ? [`${p}${k}`] : keys(v as object, `${p}${k}.`),
  );
}

describe("i18n", () => {
  it("both_languages_have_the_same_keys", () => {
    expect(keys(en).sort()).toEqual(keys(zhTW).sort());
  });

  it("fills_parameters_and_follows_the_language", () => {
    expect(t("tips.step", { n: 1, total: 2 })).toBe("1／2");
    setLang("en");
    expect(t("tips.step", { n: 1, total: 2 })).toBe("1 of 2");
    expect(t("common.gotIt")).toBe("Got it");
  });
});

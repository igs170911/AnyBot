import { readdirSync } from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { en } from "../i18n/en";
import { zhTW } from "../i18n/zh-TW";
import { skillTitle } from "./skillTitle";

describe("skillTitle", () => {
  it("only_a_built_in_skill_gets_words_of_its_own", () => {
    expect(skillTitle({ name: "docx", source: "builtin" })).toBe("Word 文件");
    expect(skillTitle({ name: "docx", source: "github" })).toBe("docx");
    expect(skillTitle({ name: "每日打卡", source: "builtin" })).toBe(
      "每日打卡",
    );
  });

  it("every_built_in_skill_with_an_english_name_has_a_title", () => {
    const dir = path.resolve(
      import.meta.dirname,
      "../../../crates/skills/builtin",
    );
    // these three carry a Chinese name in their SKILL.md
    const named = ["daily-checkin", "news-digest", "report-capture"];
    const names = readdirSync(dir).filter((n) => !named.includes(n));
    expect(Object.keys(zhTW.skills.builtin).sort()).toEqual(names.sort());
    expect(Object.keys(en.skills.builtin).sort()).toEqual(names.sort());
  });
});

import { describe, expect, it } from "vitest";
import type { SlashSkill } from "../../lib/api";
import { applySlash, matchSkills, slashQuery } from "./slash";

const sk = (name: string): SlashSkill => ({
  id: 1,
  name,
  description: "",
  hint: "",
});

describe("slashQuery", () => {
  it("opens_for_a_slash_at_the_start_and_follows_the_word", () => {
    expect(slashQuery("/", 1)).toEqual({ query: "" });
    expect(slashQuery("/xl", 3)).toEqual({ query: "xl" });
  });

  it("is_closed_after_a_space_or_in_the_middle_of_a_text", () => {
    expect(slashQuery("/xlsx 把", 8)).toBeNull();
    expect(slashQuery("看 /xl", 6)).toBeNull();
    expect(slashQuery("/etc/hosts", 10)).toBeNull();
    expect(slashQuery("hello", 5)).toBeNull();
  });

  it("is_closed_when_the_caret_is_in_a_later_word", () => {
    expect(slashQuery("/x yz", 4)).toBeNull();
  });
});

describe("matchSkills and applySlash", () => {
  it("names_that_start_with_the_text_come_first", () => {
    const got = matchSkills([sk("web-design"), sk("pdf"), sk("design")], "de");
    expect(got.map((s) => s.name)).toEqual(["design", "web-design"]);
    expect(matchSkills([sk("pdf")], "")).toHaveLength(1);
  });

  it("picking_gives_slash_name_and_a_space", () => {
    expect(applySlash(sk("xlsx"))).toEqual({ text: "/xlsx ", caret: 6 });
  });
});

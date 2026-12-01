import { describe, expect, it } from "vitest";
import { applyMention, matchMembers, mentionQuery } from "./mention";

describe("mentionQuery", () => {
  it("finds an @ at the start or after a space", () => {
    expect(mentionQuery("@", 1)).toEqual({ start: 0, query: "" });
    expect(mentionQuery("你好 @乙", 5)).toEqual({ start: 3, query: "乙" });
  });
  it("finds nothing inside a word or after the token", () => {
    expect(mentionQuery("a@b", 3)).toBeNull();
    expect(mentionQuery("@乙 你看", 6)).toBeNull();
  });
});

describe("matchMembers", () => {
  it("keeps names containing the query, ignoring case", () => {
    const m = [{ name: "Ann" }, { name: "Bob" }, { name: "甲" }];
    expect(matchMembers(m, "AN")).toEqual([{ name: "Ann" }]);
    expect(matchMembers(m, "")).toHaveLength(3);
  });
});

describe("applyMention", () => {
  it("puts the name and a space where the token was", () => {
    const at = { start: 3, query: "乙" };
    expect(applyMention("你好 @乙 再說", 5, at, "乙乙")).toEqual({
      text: "你好 @乙乙  再說",
      caret: 7,
    });
  });
});

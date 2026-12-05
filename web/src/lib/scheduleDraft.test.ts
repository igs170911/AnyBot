import { expect, it } from "vitest";
import { setScheduleDraft, takeScheduleDraft } from "./scheduleDraft";

it("hands a draft to the form once", () => {
  expect(takeScheduleDraft()).toBeNull();
  setScheduleDraft({ bot: 2, task: "x" });
  expect(takeScheduleDraft()).toEqual({ bot: 2, task: "x" });
  expect(takeScheduleDraft()).toBeNull();
});

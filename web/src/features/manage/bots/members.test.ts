import { describe, expect, it } from "vitest";
import { moveMember, toggleMember } from "./members";

describe("toggleMember", () => {
  it("adds a new member last and removes an existing one", () => {
    expect(toggleMember([1, 2], 3)).toEqual([1, 2, 3]);
    expect(toggleMember([1, 2, 3], 2)).toEqual([1, 3]);
  });
});

describe("moveMember", () => {
  it("puts the dragged member in the place of the one it is dropped on", () => {
    expect(moveMember([1, 2, 3], 3, 1)).toEqual([3, 1, 2]);
    expect(moveMember([1, 2, 3], 1, 3)).toEqual([2, 3, 1]);
  });
  it("ignores a drop on itself or on a non-member", () => {
    expect(moveMember([1, 2, 3], 2, 2)).toEqual([1, 2, 3]);
    expect(moveMember([1, 2, 3], 2, 9)).toEqual([1, 2, 3]);
  });
});

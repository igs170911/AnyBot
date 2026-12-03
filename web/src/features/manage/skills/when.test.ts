import { expect, test } from "vitest";
import { noteOf, when } from "./when";

test("a note is a known word, a restore with its number, or nothing", () => {
  expect(noteOf("edit")).toEqual({ key: "edit" });
  expect(noteOf("restore 3")).toEqual({ key: "restore", n: "3" });
  expect(noteOf("")).toBeNull();
  expect(noteOf("whatever")).toBeNull();
});

test("a moment shows month, day and the 24 hour clock", () => {
  expect(when(new Date(2026, 11, 3, 14, 5).getTime())).toMatch(/12\/3.*14:05/);
});

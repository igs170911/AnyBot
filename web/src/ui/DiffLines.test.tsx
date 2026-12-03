import { render } from "@testing-library/react";
import { expect, test } from "vitest";
import { DiffLines } from "./DiffLines";

test("added and removed lines are marked, others are plain", () => {
  const { container } = render(
    <DiffLines lines={["+ new", "- old", "  same", "+ new"]} />,
  );
  const codes = [...container.querySelectorAll("code")];
  expect(codes.map((c) => c.className)).toEqual(["add", "del", "", "add"]);
  expect(codes[2]?.textContent).toContain("same");
});

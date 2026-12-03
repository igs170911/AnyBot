import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { DiffView } from "./DiffView";

afterEach(cleanup);

describe("DiffView", () => {
  // FR-mem-32
  it("marks_added_and_taken_out_lines", () => {
    const { container } = render(
      <DiffView
        lines={[
          { op: "=", text: "名字" },
          { op: "-", text: "電話 0988" },
          { op: "+", text: "電話 0912" },
          { op: "=", text: "名字" },
        ]}
      />,
    );
    const ops = [...container.querySelectorAll("[data-op]")].map((e) =>
      e.getAttribute("data-op"),
    );
    expect(ops).toEqual(["=", "-", "+", "="]);
    expect(container.querySelector(".mem-diff-del")?.textContent).toContain(
      "0988",
    );
    expect(container.querySelector(".mem-diff-add")?.textContent).toContain(
      "0912",
    );
  });
});

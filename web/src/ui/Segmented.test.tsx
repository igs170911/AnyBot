import { readFileSync } from "node:fs";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Segmented } from "./Segmented";

afterEach(cleanup);

describe("Segmented", () => {
  it("marks_the_chosen_option_and_reports_a_change", () => {
    const onChange = vi.fn();
    render(
      <Segmented
        label="range"
        value="a"
        options={[
          { value: "a", label: "All" },
          { value: "b", label: "Part" },
        ]}
        onChange={onChange}
      />,
    );
    expect(screen.getByLabelText("All").closest("label")?.className).toBe("on");
    fireEvent.click(screen.getByLabelText("Part"));
    expect(onChange).toHaveBeenCalledWith("b");
  });

  it("never_breaks_a_label_and_scrolls_sideways_when_too_narrow", () => {
    // jsdom does no layout, so check the rule itself
    const css = readFileSync("src/app.css", "utf8");
    const label = css.slice(css.indexOf(".seg label {"));
    expect(label.slice(0, label.indexOf("}"))).toMatch(/white-space: nowrap/);
    const seg = css.slice(css.indexOf(".seg {"));
    expect(seg.slice(0, seg.indexOf("}"))).toMatch(/overflow-x: auto/);
  });
});

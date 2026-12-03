import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Slider } from "./Slider";

afterEach(cleanup);

describe("Slider", () => {
  it("is_a_range_input_that_reports_changes", () => {
    const onChange = vi.fn();
    render(
      <Slider aria-label="hue" min={0} max={9} value={3} onChange={onChange} />,
    );
    const el = screen.getByLabelText("hue") as HTMLInputElement;
    expect(el.type).toBe("range");
    expect(el.className).toContain("ui-slider");
    fireEvent.change(el, { target: { value: "5" } });
    expect(onChange).toHaveBeenCalledOnce();
  });
});

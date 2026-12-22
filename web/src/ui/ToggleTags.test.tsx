import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ToggleTags } from "./ToggleTags";
import { ZoomBar } from "./ZoomBar";

afterEach(cleanup);

describe("ToggleTags", () => {
  it("shows_what_is_on_and_keeps_the_order_of_the_options", () => {
    const onChange = vi.fn();
    render(
      <ToggleTags
        label="kinds"
        value={["b"]}
        options={[
          { value: "a", label: "A", color: "--blue", count: 3 },
          { value: "b", label: "B" },
        ]}
        onChange={onChange}
      />,
    );
    const a = screen.getByRole("button", { name: "A 3" });
    expect(a.getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(a);
    expect(onChange).toHaveBeenLastCalledWith(["a", "b"]);
    fireEvent.click(screen.getByRole("button", { name: "B" }));
    expect(onChange).toHaveBeenLastCalledWith([]);
  });
});

describe("ZoomBar", () => {
  it("zooms_both_ways_and_fits", () => {
    const zoom = vi.fn();
    const fit = vi.fn();
    render(<ZoomBar z={0.5} zoom={zoom} fit={fit} />);
    expect(screen.getByText("50%")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "放大" }));
    fireEvent.click(screen.getByRole("button", { name: "縮小" }));
    fireEvent.click(screen.getByRole("button", { name: "符合畫面" }));
    expect(zoom.mock.calls.map((c) => c[0] > 1)).toEqual([true, false]);
    expect(fit).toHaveBeenCalledTimes(1);
  });
});

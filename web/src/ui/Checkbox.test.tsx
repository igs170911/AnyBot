import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Checkbox } from "./Checkbox";

afterEach(cleanup);

describe("Checkbox", () => {
  it("shows_its_state_and_asks_for_the_opposite_when_clicked", () => {
    const onChange = vi.fn();
    render(<Checkbox label="notes.md" checked={false} onChange={onChange} />);
    const box = screen.getByRole("checkbox", { name: "notes.md" });
    expect((box as HTMLInputElement).checked).toBe(false);
    fireEvent.click(box);
    expect(onChange).toHaveBeenCalledWith(true);
    cleanup();
    render(<Checkbox label="notes.md" checked onChange={onChange} />);
    const on = screen.getByRole("checkbox", { name: "notes.md" });
    expect((on as HTMLInputElement).checked).toBe(true);
    fireEvent.click(on);
    expect(onChange).toHaveBeenLastCalledWith(false);
  });
});

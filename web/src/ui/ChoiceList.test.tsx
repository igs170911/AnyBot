import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ChoiceList } from "./ChoiceList";

afterEach(cleanup);

const items = [
  { key: "a", text: "甲" },
  { key: "b", text: "乙" },
];

describe("ChoiceList", () => {
  it("numbers_the_rows_and_a_click_picks_that_one", () => {
    const onPick = vi.fn();
    render(<ChoiceList label="選" items={items} onPick={onPick} />);
    expect(screen.getByRole("group", { name: "選" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "乙" }));
    expect(onPick).toHaveBeenCalledWith(1);
  });

  it("number_keys_pick_unless_typing_or_out_of_range", () => {
    const onPick = vi.fn();
    render(
      <>
        <textarea aria-label="box" />
        <ChoiceList label="選" items={items} onPick={onPick} />
      </>,
    );
    fireEvent.keyDown(window, { key: "1" });
    expect(onPick).toHaveBeenLastCalledWith(0);
    fireEvent.keyDown(window, { key: "3" });
    fireEvent.keyDown(window, { key: "a" });
    fireEvent.keyDown(window, { key: "2", ctrlKey: true });
    expect(onPick).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(screen.getByLabelText("box"), { key: "2" });
    expect(onPick).toHaveBeenCalledTimes(1);
  });
});

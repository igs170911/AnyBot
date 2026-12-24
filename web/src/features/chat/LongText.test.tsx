import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { t } from "../../i18n";
import { isLong, LongText } from "./LongText";

describe("a long message", () => {
  it("folds_past_twelve_lines_or_six_hundred_characters", () => {
    expect(isLong(Array(12).fill("行").join("\n"))).toBe(false);
    expect(isLong(Array(13).fill("行").join("\n"))).toBe(true);
    expect(isLong("字".repeat(600))).toBe(false);
    expect(isLong("字".repeat(601))).toBe(true);
  });

  it("opens_and_folds_on_a_press_and_a_short_one_has_no_button", () => {
    const { container, rerender } = render(<LongText text="短">短</LongText>);
    expect(screen.queryByRole("button")).toBeNull();
    const long = "字".repeat(601);
    rerender(<LongText text={long}>{long}</LongText>);
    expect(container.querySelector(".bubble-fold")).toBeTruthy();
    fireEvent.click(screen.getByText(t("chat.msg.whole")));
    expect(container.querySelector(".bubble-fold")).toBeNull();
    fireEvent.click(screen.getByText(t("chat.msg.less")));
    expect(container.querySelector(".bubble-fold")).toBeTruthy();
  });
});

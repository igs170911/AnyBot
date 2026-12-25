import { act, cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { Waiting, waitWords } from "./Waiting";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Waiting", () => {
  it("says_nothing_at_first_then_how_long_then_that_one_can_go", () => {
    expect(waitWords(0, 3000)).toBe("");
    // the two clocks can differ
    expect(waitWords(5000, 0)).toBe("");
    expect(waitWords(0, 12_400)).toBe(
      t("chat.wait.still", { time: t("chat.wait.seconds", { n: 12 }) }),
    );
    expect(waitWords(0, 130_000)).toBe(
      t("chat.wait.long", { time: t("chat.wait.minutes", { n: 2 }) }),
    );
  });

  it("counts_on_by_itself", () => {
    vi.useFakeTimers();
    const { container } = render(<Waiting since={Date.now()} />);
    expect(container.textContent).toBe("");
    act(() => vi.advanceTimersByTime(10_000));
    expect(container.textContent).toContain("10");
  });
});

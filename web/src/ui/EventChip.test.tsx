import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { DayToggles } from "./DayToggles";
import { EventChip } from "./EventChip";

describe("EventChip", () => {
  // FR-sch-14
  it("says how it went in its name and looks", () => {
    const click = vi.fn();
    const { container } = render(
      <EventChip
        kind="done"
        time="07:30"
        title="晨報"
        tags={["手動"]}
        onClick={click}
      />,
    );
    const b = screen.getByRole("button", { name: "07:30 晨報 完成 手動" });
    fireEvent.click(b);
    expect(click).toHaveBeenCalled();
    expect(container.querySelector(".ev-ran")).not.toBeNull();
  });

  it("is dashed to come, grey paused, red missed, one line in a month", () => {
    const { container, rerender } = render(
      <EventChip kind="planned" time="09:00" title="週報" />,
    );
    expect(container.querySelector(".ev-planned")).not.toBeNull();
    rerender(<EventChip kind="paused" time="09:00" title="週報" />);
    expect(
      container.querySelector("button")?.getAttribute("aria-label"),
    ).toContain("已暫停");
    rerender(<EventChip kind="missed" time="09:00" title="週報" line />);
    expect(container.querySelector(".ev-missed.ev-line")).not.toBeNull();
    rerender(<EventChip kind="running" time="09:00" title="週報" />);
    expect(container.querySelector(".ev-dot")).not.toBeNull();
  });
});

describe("DayToggles", () => {
  it("adds and takes off days, kept in the week's order", () => {
    const set = vi.fn();
    const opts = [
      { value: "mo", label: "一" },
      { value: "tu", label: "二" },
      { value: "th", label: "四" },
    ];
    render(
      <DayToggles label="星期" value={["th"]} options={opts} onChange={set} />,
    );
    expect(
      screen.getByRole("button", { name: "四" }).getAttribute("aria-pressed"),
    ).toBe("true");
    fireEvent.click(screen.getByRole("button", { name: "一" }));
    expect(set).toHaveBeenLastCalledWith(["mo", "th"]);
    fireEvent.click(screen.getByRole("button", { name: "四" }));
    expect(set).toHaveBeenLastCalledWith([]);
  });
});

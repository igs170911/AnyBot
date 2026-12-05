import { expect, it, vi } from "vitest";
import { type MessageOps, scheduleItems } from "./messageOps";

// FR-sch-19
it("「⋯ › 排程這則」 hands the words, as plain text, to the schedule form", () => {
  const onSchedule = vi.fn();
  const ops = { onSchedule } as unknown as MessageOps;
  const [item] = scheduleItems(ops, "**每天**整理新聞");
  expect(item.label).toBe("排程這則");
  item.run();
  expect(onSchedule).toHaveBeenCalledWith("每天整理新聞");
  expect(scheduleItems(ops, "  ")).toEqual([]);
  expect(scheduleItems({} as MessageOps, "x")).toEqual([]);
});

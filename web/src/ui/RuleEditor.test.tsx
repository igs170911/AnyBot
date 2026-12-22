import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import fc from "fast-check";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  formOf,
  newRuleForm,
  type RuleForm,
  ruleOf,
} from "../lib/scheduleRule";
import { RuleEditor } from "./RuleEditor";

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

let latest: RuleForm;

function Harness({ start }: { start?: Partial<RuleForm> }) {
  const [f, setF] = useState<RuleForm>({
    ...newRuleForm(Date.UTC(2026, 11, 7, 12)),
    ...start,
  });
  latest = f;
  return <RuleEditor value={f} set={(p) => setF({ ...f, ...p })} />;
}

const pick = (label: string, option: string) => {
  fireEvent.click(screen.getByRole("button", { name: label }));
  fireEvent.click(screen.getByRole("option", { name: option }));
};

describe("RuleEditor", () => {
  // FR-sch-2
  it("shows the inputs of the picked frequency and resets 「進階」 when it changes", () => {
    render(<Harness />);
    expect(screen.getByRole("group", { name: "星期幾" })).toBeTruthy();
    expect(screen.queryByLabelText("日期")).toBeNull();
    fireEvent.click(screen.getByRole("radio", { name: "一次" }));
    expect(latest.basic).toBe("once");
    expect(screen.getByLabelText("日期")).toBeTruthy();
    fireEvent.change(screen.getByLabelText("日期"), {
      target: { value: "2026-12-25" },
    });
    expect(ruleOf(latest)).toMatchObject({ freq: "once", date: "2026-12-25" });
    fireEvent.click(screen.getByRole("radio", { name: "每月" }));
    fireEvent.change(screen.getByLabelText("幾號"), {
      target: { value: "15" },
    });
    fireEvent.change(screen.getByLabelText("時間"), {
      target: { value: "18:30" },
    });
    expect(ruleOf(latest)).toMatchObject({
      freq: "months",
      day: 15,
      time: "18:30",
    });
  });

  it("toggles weekdays", () => {
    render(<Harness />);
    const before = latest.days.length;
    fireEvent.click(screen.getByRole("button", { name: "三" }));
    expect(latest.days.length).not.toBe(before);
  });

  // FR-sch-2
  it("advanced: every-N-minutes hides the time, yearly asks month and day", () => {
    render(<Harness />);
    fireEvent.click(screen.getByRole("button", { name: "進階" }));
    pick("其他頻率", "每 N 分鐘");
    expect(latest.adv).toBe("minutes");
    expect(latest.every).toBe(30);
    expect(screen.queryByLabelText("時間")).toBeNull();
    fireEvent.change(screen.getByLabelText("每幾個"), {
      target: { value: "5" },
    });
    expect(ruleOf(latest)).toEqual({ freq: "minutes", every: 5 });
    pick("其他頻率", "每年");
    expect(screen.getByLabelText("幾月")).toBeTruthy();
    fireEvent.change(screen.getByLabelText("幾月"), { target: { value: "3" } });
    expect(latest.month).toBe(3);
    pick("其他頻率", "每 N 小時");
    expect(latest.every).toBe(5);
    expect(screen.queryByText("錯過的")).toBeNull();
  });

  it("calls back through the props only", () => {
    const set = vi.fn();
    render(<RuleEditor value={newRuleForm(0)} set={set} />);
    fireEvent.click(screen.getByRole("radio", { name: "每天" }));
    expect(set).toHaveBeenCalledWith({
      basic: "days",
      adv: "none",
      every: 1,
    });
  });

  it("a number typed for one frequency is never sent with another one where it is not shown", () => {
    const advs = [
      "每 N 分鐘",
      "每 N 小時",
      "每 N 天",
      "每 N 週",
      "每年",
      "每個工作日",
    ];
    const basics = ["一次", "每天", "每週", "每月"];
    const step = fc.oneof(
      fc.record({
        adv: fc.constantFrom(...advs),
        n: fc.integer({ min: 2, max: 99 }),
      }),
      fc.record({ basic: fc.constantFrom(...basics) }),
    );
    fc.assert(
      fc.property(
        fc.array(step, { minLength: 1, maxLength: 4 }),
        fc.constantFrom(...basics),
        (steps, last) => {
          cleanup();
          render(<Harness />);
          fireEvent.click(screen.getByRole("button", { name: "進階" }));
          for (const s of [...steps, { adv: "不用", n: 1 }, { basic: last }]) {
            if ("basic" in s)
              fireEvent.click(screen.getByRole("radio", { name: s.basic }));
            else {
              pick("其他頻率", s.adv);
              const every = screen.queryByLabelText("每幾個");
              if (every) fireEvent.change(every, { target: { value: s.n } });
            }
          }
          expect(screen.queryByLabelText("每幾個")).toBeNull();
          expect(ruleOf(latest).every).toBeUndefined();
        },
      ),
      { numRuns: 20 },
    );
  });

  it("a rule of every 3 months keeps its number until another frequency is picked", () => {
    const start = formOf(
      { freq: "months", every: 3, day: 5, time: "09:00" },
      0,
    );
    render(<Harness start={start} />);
    fireEvent.change(screen.getByLabelText("時間"), {
      target: { value: "10:00" },
    });
    expect(ruleOf(latest)).toMatchObject({ freq: "months", every: 3 });
    fireEvent.click(screen.getByRole("radio", { name: "每月" }));
    expect(ruleOf(latest)).toMatchObject({ freq: "months", every: 3 });
  });
});

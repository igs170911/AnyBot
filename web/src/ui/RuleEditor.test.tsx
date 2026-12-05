import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MissedChoice } from "../lib/api/schedule";
import { newRuleForm, type RuleForm, ruleOf } from "../lib/scheduleRule";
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
let latestMissed: MissedChoice;

function Harness({ start }: { start?: Partial<RuleForm> }) {
  const [f, setF] = useState<RuleForm>({
    ...newRuleForm(Date.UTC(2026, 11, 7, 12)),
    ...start,
  });
  const [missed, setMissed] = useState<MissedChoice>("once");
  latest = f;
  latestMissed = missed;
  return (
    <RuleEditor
      value={f}
      set={(p) => setF({ ...f, ...p })}
      missed={missed}
      setMissed={setMissed}
    />
  );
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

  // FR-sch-8
  it("advanced: every-N-minutes hides the time, yearly asks month and day, and missed is chosen", () => {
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
    fireEvent.click(screen.getByRole("radio", { name: "跳過" }));
    expect(latestMissed).toBe("skip");
  });

  it("calls back through the props only", () => {
    const set = vi.fn();
    render(
      <RuleEditor
        value={newRuleForm(0)}
        set={set}
        missed="skip"
        setMissed={vi.fn()}
      />,
    );
    fireEvent.click(screen.getByRole("radio", { name: "每天" }));
    expect(set).toHaveBeenCalledWith({ basic: "days", adv: "none" });
  });
});

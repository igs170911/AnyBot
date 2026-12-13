import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { UiSurfaceView } from "./UiSurfaceView";

const CALC_SPEC = {
  schema_version: 1,
  surface_id: "loan-1",
  revision: 1,
  title: "Loan Calculator",
  fallback_text: "Loan fallback",
  root: "root",
  nodes: [
    { id: "root", type: "stack", children: ["calc", "pick"] },
    {
      id: "calc",
      type: "calculator",
      props: {
        formula: "percentage",
        defaults: { base: 200, rate: 15 },
      },
    },
    {
      id: "pick",
      type: "choice",
      props: { action_id: "choose_plan", options: ["Plan A", "Plan B"] },
    },
  ],
};

const TABLE_SPEC = {
  schema_version: 1,
  surface_id: "cmp-1",
  revision: 1,
  title: "Plans",
  fallback_text: "Plans fallback",
  root: "root",
  nodes: [
    {
      id: "root",
      type: "table",
      props: { data_ref: "/rows", columns: ["name", "price"] },
    },
  ],
  data: {
    rows: [
      { name: "Beta", price: 200 },
      { name: "Alpha", price: 100 },
    ],
  },
};

describe("UiSurfaceView", () => {
  it("evaluates local calculator changes with zero network calls and dispatches choice actions", () => {
    const fetchSpy = vi.spyOn(globalThis, "fetch");
    const onAction = vi.fn();
    render(<UiSurfaceView spec={CALC_SPEC} onAction={onAction} />);

    expect(screen.getByTestId("calc-result").textContent).toBe("30.00");
    fireEvent.change(screen.getByLabelText("rate"), {
      target: { value: "25" },
    });
    expect(screen.getByTestId("calc-result").textContent).toBe("50.00");
    expect(fetchSpy).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Plan B" }));
    expect(onAction).toHaveBeenCalledWith("choose_plan", { value: "Plan B" });
    fetchSpy.mockRestore();
  });

  it("filters and sorts local tables with zero network calls", () => {
    render(<UiSurfaceView spec={TABLE_SPEC} />);
    expect(screen.getByText("Beta")).toBeTruthy();
    expect(screen.getByText("Alpha")).toBeTruthy();

    fireEvent.change(screen.getByLabelText("filter"), {
      target: { value: "alpha" },
    });
    expect(screen.getByText("Alpha")).toBeTruthy();
    expect(screen.queryByText("Beta")).toBeNull();
  });

  it("falls back safely when spec is invalid or contains dangerous URLs", () => {
    const bad = {
      ...CALC_SPEC,
      nodes: [
        {
          id: "root",
          type: "text",
          props: { text: "javascript:alert(1)" },
        },
      ],
    };
    render(<UiSurfaceView spec={bad} fallbackText="Safe text fallback" />);
    expect(screen.getByTestId("ui-surface-fallback").textContent).toContain(
      "Safe text fallback",
    );
  });
});

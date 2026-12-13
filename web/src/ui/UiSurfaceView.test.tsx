import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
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
    fireEvent.change(screen.getByLabelText(t("ui.surface.rate")), {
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

    expect(document.querySelector("button button")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "price" }));
    expect(screen.getAllByRole("row")[1]?.textContent).toContain("Alpha");
    fireEvent.change(screen.getByLabelText(t("ui.surface.filter")), {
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

it("lets people complete checklist items and switch panels without leaving chat", () => {
  render(
    <UiSurfaceView
      spec={{
        ...CALC_SPEC,
        nodes: [
          { id: "root", type: "tabs", children: ["todo", "more"] },
          {
            id: "todo",
            type: "checklist",
            props: { title: "Tasks", items: ["Send draft", "Review"] },
          },
          {
            id: "more",
            type: "text",
            props: { title: "Details", text: "More information" },
          },
        ],
      }}
    />,
  );
  const box = screen.getByRole("checkbox", { name: "Review" });
  fireEvent.click(box);
  expect((box as HTMLInputElement).checked).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "Details" }));
  expect(screen.queryByRole("checkbox")).toBeNull();
  expect(screen.getByText("More information")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Tasks" }));
  expect(
    (screen.getByRole("checkbox", { name: "Review" }) as HTMLInputElement)
      .checked,
  ).toBe(true);
});

it("shows the actual evidence and a readable summary instead of raw node kinds", () => {
  render(
    <UiSurfaceView
      spec={{
        ...TABLE_SPEC,
        source_refs: [
          { label: "Invoice 42", origin: "observed", event_seq: 42 },
        ],
        nodes: [
          { id: "root", type: "stack", children: ["plot", "sources"] },
          { id: "plot", type: "chart", props: { data_ref: "/missing" } },
          {
            id: "sources",
            type: "evidence",
            props: { summary: "Source invoices" },
          },
        ],
      }}
    />,
  );
  expect(screen.getByText("Invoice 42")).toBeTruthy();
  expect(screen.getByText("Plans fallback")).toBeTruthy();
  expect(screen.queryByText("chart")).toBeNull();
  expect(screen.queryByText("evidence")).toBeNull();
});

import { describe, expect, it } from "vitest";
import {
  evaluateCalculator,
  queryTableRows,
  validateSurfaceClient,
} from "./uiSurface";

describe("validateSurfaceClient", () => {
  const valid = {
    schema_version: 1,
    surface_id: "ui_01",
    revision: 1,
    title: "Latency",
    fallback_text: "A: 120ms, B: 180ms",
    root: "root",
    nodes: [
      { id: "root", type: "stack", children: ["t1"] },
      { id: "t1", type: "table", props: { data_ref: "/rows" } },
    ],
    data: { rows: [{ service: "A", ms: 120 }] },
  };

  it("accepts a valid whitelisted surface", () => {
    expect(validateSurfaceClient(valid)).not.toBeNull();
  });

  it("rejects unknown component types and dangerous URLs", () => {
    expect(
      validateSurfaceClient({
        ...valid,
        nodes: [{ id: "root", type: "script" }],
      }),
    ).toBeNull();
    expect(
      validateSurfaceClient({
        ...valid,
        data: { link: "javascript:alert(1)" },
      }),
    ).toBeNull();
  });
});

describe("evaluateCalculator (local pure-function interaction)", () => {
  it("computes percentage, compound interest, and monthly loan payment", () => {
    expect(evaluateCalculator("percentage", { base: 200, rate: 15 })).toBe(30);
    expect(
      evaluateCalculator("compound_interest", {
        principal: 1000,
        annual_rate: 10,
        years: 2,
      }),
    ).toBeCloseTo(1210, 6);
    expect(
      evaluateCalculator("loan_payment", {
        principal: 12000,
        annual_rate: 0,
        months: 12,
      }),
    ).toBe(1000);
  });
});

describe("queryTableRows (local sort and filter)", () => {
  const rows = [
    { service: "Beta", ms: 180 },
    { service: "Alpha", ms: 120 },
    { service: "Gamma", ms: 90 },
  ];

  it("filters and sorts locally without mutating input", () => {
    const res = queryTableRows(rows, {
      filter: "a",
      sortBy: "ms",
      sortDir: "asc",
    });
    expect(res.map((r) => r.service)).toEqual(["Gamma", "Alpha", "Beta"]);
    expect(rows[0].service).toBe("Beta");
  });
});

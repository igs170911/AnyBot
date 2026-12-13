import fc from "fast-check";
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

  // INV-ui-3
  it("checks depth, reachability, cycles, and referenced data before rendering", () => {
    fc.assert(
      fc.property(
        fc.integer({ min: 1, max: 24 }),
        fc.integer({ min: 0, max: 1001 }),
        (depth, count) => {
          const nodes = Array.from({ length: depth }, (_, i) => ({
            id: String(i),
            type: "stack",
            children: i + 1 < depth ? [String(i + 1)] : [],
          }));
          const chain = { ...valid, root: "0", nodes };
          expect(Boolean(validateSurfaceClient(chain))).toBe(depth <= 12);
          nodes[depth - 1].children = ["0"];
          expect(validateSurfaceClient(chain)).toBeNull();
          for (const [type, limit] of [
            ["table", 200],
            ["chart", 1000],
          ] as const) {
            const spec = {
              ...valid,
              nodes: [
                { id: "root", type, props: { data_ref: "/nested/a~1b" } },
              ],
              data: { nested: { "a/b": Array(count).fill(1) } },
            };
            expect(Boolean(validateSurfaceClient(spec))).toBe(count <= limit);
          }
        },
      ),
    );
    expect(validateSurfaceClient({ ...valid, root: "t1" })).toBeNull();
    expect(
      validateSurfaceClient({ ...valid, nodes: [valid.nodes[0]] }),
    ).toBeNull();
    expect(
      validateSurfaceClient({ ...valid, title: "x".repeat(65536) }),
    ).toBeNull();
  });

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

it("supports the percentage rate field from chat and keeps payments finite for tiny rates", () => {
  fc.assert(
    fc.property(
      fc.integer({ min: 1, max: 1_000_000_000 }),
      fc.integer({ min: 1, max: 480 }),
      fc.constantFrom(0, 1e-14, 2.5, 10),
      (principal, months, rate) => {
        const result = evaluateCalculator("loan_payment", {
          principal,
          months,
          annual_rate_pct: rate,
        });
        expect(result).toBe(
          evaluateCalculator("loan_payment", {
            principal,
            months,
            annual_rate: rate,
          }),
        );
        expect(Number.isFinite(result)).toBe(true);
        if (rate < 1e-10) expect(result).toBeCloseTo(principal / months, 4);
      },
    ),
  );
});

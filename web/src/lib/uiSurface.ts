/**
 * Native declarative UI surface client validator and local pure-function
 * interaction helpers (M4 U-4, U-6). Zero model calls, zero eval.
 */

export type NodeKind =
  | "stack"
  | "grid"
  | "card"
  | "text"
  | "stat"
  | "badge"
  | "table"
  | "chart"
  | "choice"
  | "calculator"
  | "checklist"
  | "disclosure"
  | "tabs"
  | "evidence";

export interface UiNodeSpec {
  id: string;
  type: NodeKind;
  children?: string[];
  props?: Record<string, unknown>;
}

export interface UiSurfaceSpec {
  schema_version: 1;
  surface_id: string;
  revision: number;
  title: string;
  fallback_text: string;
  root: string;
  nodes: UiNodeSpec[];
  actions?: { id: string; kind: string; label?: string }[];
  data?: Record<string, unknown>;
  source_refs?: { label: string; origin?: string; event_seq?: number | null }[];
}

export type CalculatorFormula =
  | "loan_payment"
  | "compound_interest"
  | "percentage";

const ALLOWED_KINDS = new Set<string>([
  "stack",
  "grid",
  "card",
  "text",
  "stat",
  "badge",
  "table",
  "chart",
  "choice",
  "calculator",
  "checklist",
  "disclosure",
  "tabs",
  "evidence",
]);

const FORBIDDEN_KEYS = new Set(["__proto__", "constructor", "prototype"]);

function hasUnsafeValue(v: unknown): boolean {
  if (typeof v === "string") {
    const low = v.trim().toLowerCase();
    return (
      low.startsWith("javascript:") ||
      low.startsWith("vbscript:") ||
      low.startsWith("data:text/html")
    );
  }
  if (Array.isArray(v)) {
    return v.some(hasUnsafeValue);
  }
  if (v !== null && typeof v === "object") {
    for (const [k, val] of Object.entries(v)) {
      if (FORBIDDEN_KEYS.has(k) || hasUnsafeValue(val)) {
        return true;
      }
    }
  }
  return false;
}

/** Match the server's JSON pointers, including keys containing / and ~. */
export function surfaceData(data: unknown, ref: unknown): unknown[] {
  if (typeof ref !== "string") return [];
  let current = data;
  for (const token of ref.replace(/^\//, "").split("/")) {
    const key = token.replaceAll("~1", "/").replaceAll("~0", "~");
    if (!current || typeof current !== "object" || !Object.hasOwn(current, key))
      return [];
    current = (current as Record<string, unknown>)[key];
  }
  return Array.isArray(current) ? current : [];
}

// INV-ui-3: cap expansion as well as depth, even when nodes share children.
function validTree(root: string, nodes: Map<string, string[]>) {
  const seen = new Set<string>();
  const path = new Set<string>();
  let expanded = 0;
  function visit(id: string): boolean {
    const children = nodes.get(id);
    if (!children || path.has(id) || path.size >= 12 || ++expanded > 128)
      return false;
    path.add(id);
    seen.add(id);
    const ok = children.every(visit);
    path.delete(id);
    return ok;
  }
  return visit(root) && seen.size === nodes.size;
}

/** Validate an incoming native UI surface spec before rendering. */
export function validateSurfaceClient(spec: unknown): UiSurfaceSpec | null {
  if (spec === null || typeof spec !== "object") return null;
  const s = spec as Record<string, unknown>;
  if (s.schema_version !== 1) return null;
  if (typeof s.surface_id !== "string" || s.surface_id.length === 0) {
    return null;
  }
  if (typeof s.root !== "string" || s.root.length === 0) return null;
  if (typeof s.fallback_text !== "string") return null;
  if (!Array.isArray(s.nodes) || s.nodes.length > 128) return null;
  if (typeof s.title !== "string" || !Number.isSafeInteger(s.revision))
    return null;
  try {
    if (new TextEncoder().encode(JSON.stringify(spec)).length > 65536)
      return null;
  } catch {
    return null;
  }
  if (
    s.source_refs !== undefined &&
    (!Array.isArray(s.source_refs) ||
      !s.source_refs.every((ref) => typeof ref?.label === "string"))
  )
    return null;
  const ids = new Map<string, string[]>();
  for (const raw of s.nodes) {
    if (raw === null || typeof raw !== "object") return null;
    const node = raw as Record<string, unknown>;
    if (typeof node.id !== "string" || ids.has(node.id)) return null;
    if (typeof node.type !== "string" || !ALLOWED_KINDS.has(node.type)) {
      return null;
    }
    const children = node.children === undefined ? [] : node.children;
    if (
      !Array.isArray(children) ||
      !children.every((c) => typeof c === "string")
    )
      return null;
    const props = node.props as Record<string, unknown> | undefined;
    const count = surfaceData(s.data, props?.data_ref).length;
    if (
      (node.type === "chart" && count > 1000) ||
      (node.type === "table" && count > 200)
    )
      return null;
    const labels =
      node.type === "choice"
        ? props?.options
        : node.type === "checklist"
          ? props?.items
          : undefined;
    if (
      labels !== undefined &&
      (!Array.isArray(labels) || !labels.every((l) => typeof l === "string"))
    )
      return null;
    ids.set(node.id, children);
  }
  if (
    s.actions !== undefined &&
    (!Array.isArray(s.actions) ||
      !s.actions.every(
        (a) => a && typeof a.id === "string" && typeof a.kind === "string",
      ))
  )
    return null;
  if (!validTree(s.root, ids)) return null;
  if (hasUnsafeValue(s.data) || hasUnsafeValue(s.nodes)) return null;
  return spec as UiSurfaceSpec;
}

/**
 * Pure-function local calculator evaluator (M4 U-6).
 * Runs synchronously on slider/input changes with zero model calls.
 */
export function evaluateCalculator(
  formula: CalculatorFormula,
  inputs: Record<string, number>,
): number | null {
  switch (formula) {
    case "percentage": {
      const base = inputs.base;
      const rate = inputs.rate;
      if (!Number.isFinite(base) || !Number.isFinite(rate)) return null;
      return (base * rate) / 100;
    }
    case "compound_interest": {
      const principal = inputs.principal;
      const annualRate = inputs.annual_rate ?? inputs.annual_rate_pct;
      const years = inputs.years;
      if (
        !Number.isFinite(principal) ||
        !Number.isFinite(annualRate) ||
        !Number.isFinite(years) ||
        principal < 0 ||
        years < 0
      ) {
        return null;
      }
      return principal * (1 + annualRate / 100) ** years;
    }
    case "loan_payment": {
      const principal = inputs.principal;
      const annualRate = inputs.annual_rate ?? inputs.annual_rate_pct;
      const months = inputs.months;
      if (
        !Number.isFinite(principal) ||
        !Number.isFinite(annualRate) ||
        !Number.isFinite(months) ||
        principal < 0 ||
        months <= 0
      ) {
        return null;
      }
      const r = annualRate / 100 / 12;
      if (r === 0) return principal / months;
      const payment = (principal * r) / -Math.expm1(-months * Math.log1p(r));
      return Number.isFinite(payment) ? payment : null;
    }
    default: {
      return null;
    }
  }
}

export interface TableQueryOptions {
  filter?: string;
  sortBy?: string;
  sortDir?: "asc" | "desc";
}

/** Local table filter and sort helper (M4 U-6). Zero model calls. */
export function queryTableRows(
  rows: readonly Record<string, unknown>[],
  opts: TableQueryOptions,
): Record<string, unknown>[] {
  const needle = opts.filter?.trim().toLowerCase() ?? "";
  let out = needle
    ? rows.filter((row) =>
        Object.values(row).some((v) =>
          String(v ?? "")
            .toLowerCase()
            .includes(needle),
        ),
      )
    : [...rows];
  const sortBy = opts.sortBy;
  if (sortBy) {
    const dir = opts.sortDir === "desc" ? -1 : 1;
    out = out.sort((a, b) => {
      const av = a[sortBy];
      const bv = b[sortBy];
      if (typeof av === "number" && typeof bv === "number") {
        return (av - bv) * dir;
      }
      return String(av ?? "").localeCompare(String(bv ?? "")) * dir;
    });
  }
  return out;
}

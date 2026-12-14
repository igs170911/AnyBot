import { type ReactNode, useMemo, useState } from "react";
import { type Key, useT } from "../i18n";
import {
  type CalculatorFormula,
  evaluateCalculator,
  queryTableRows,
  surfaceData,
  type UiNodeSpec,
  type UiSurfaceSpec,
  validateSurfaceClient,
} from "../lib/uiSurface";
import { Button } from "./Button";
import { Diagram } from "./markdown/diagram/Diagram";
import { Table } from "./markdown/Table";
import "./UiSurfaceView.css";

export interface UiSurfaceViewProps {
  spec: unknown;
  fallbackText?: string;
  selection?: unknown;
  selections?: Record<string, Record<string, unknown>>;
  onAction?: (actionId: string, payload: Record<string, unknown>) => void;
}

function resolveRows(
  data: Record<string, unknown> | undefined,
  ref: unknown,
): Record<string, unknown>[] {
  const raw = surfaceData(data, ref);
  return raw.filter(
    (r): r is Record<string, unknown> => r !== null && typeof r === "object",
  );
}

function LocalTable({
  node,
  data,
}: {
  node: UiNodeSpec;
  data: Record<string, unknown> | undefined;
}) {
  const t = useT();
  const rows = useMemo(
    () => resolveRows(data, node.props?.data_ref),
    [data, node.props?.data_ref],
  );
  const columns = useMemo(() => {
    const declared = node.props?.columns;
    if (
      Array.isArray(declared) &&
      declared.every((c) => typeof c === "string")
    ) {
      return declared as string[];
    }
    return rows.length > 0 ? Object.keys(rows[0]) : [];
  }, [node.props?.columns, rows]);

  const [filterText, setFilterText] = useState("");
  const [sortKey, setSortKey] = useState<string | undefined>(undefined);
  const [sortDir, setSortDir] = useState<"asc" | "desc">("asc");

  const visible = useMemo(
    () =>
      queryTableRows(rows, {
        filter: filterText,
        sortBy: sortKey,
        sortDir,
      }),
    [rows, filterText, sortKey, sortDir],
  );

  const toggleSort = (col: string) => {
    if (sortKey === col) {
      setSortDir((d) => (d === "asc" ? "desc" : "asc"));
    } else {
      setSortKey(col);
      setSortDir("asc");
    }
  };

  return (
    <div className="md ui-surf-stack">
      <div className="ui-surf-table-tools">
        <input
          type="search"
          aria-label={t("ui.surface.filter")}
          placeholder={t("ui.surface.filter")}
          value={filterText}
          onChange={(e) => setFilterText(e.target.value)}
        />
      </div>
      <Table>
        <thead>
          <tr>
            {columns.map((col) => (
              <th
                key={col}
                aria-sort={
                  sortKey === col
                    ? sortDir === "asc"
                      ? "ascending"
                      : "descending"
                    : undefined
                }
              >
                <Button variant="ghost" onClick={() => toggleSort(col)}>
                  {col}
                  {sortKey === col ? (sortDir === "asc" ? " ↑" : " ↓") : ""}
                </Button>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {visible.map((row) => (
            <tr key={columns.map((c) => String(row[c] ?? "")).join("|")}>
              {columns.map((col) => (
                <td key={col}>{String(row[col] ?? "")}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </Table>
    </div>
  );
}

const fieldLabels = new Map<string, Key>([
  ["principal", "ui.surface.principal"],
  ["annual_rate_pct", "ui.surface.annualRate"],
  ["annual_rate", "ui.surface.annualRate"],
  ["months", "ui.surface.months"],
  ["years", "ui.surface.years"],
  ["base", "ui.surface.base"],
  ["rate", "ui.surface.rate"],
]);

function LocalCalculator({ node }: { node: UiNodeSpec }) {
  const t = useT();
  const field = (key: string) => {
    const label = fieldLabels.get(key);
    return label ? t(label) : key;
  };
  const formula = (node.props?.formula ?? "loan_payment") as CalculatorFormula;
  const initial = (node.props?.defaults ?? {
    principal: 1000000,
    annual_rate: 2.0,
    months: 240,
  }) as Record<string, number>;
  const [inputs, setInputs] = useState<Record<string, number>>(initial);
  const result = useMemo(
    () => evaluateCalculator(formula, inputs),
    [formula, inputs],
  );

  return (
    <div className="ui-surf-calc">
      {Object.entries(inputs).map(([key, val]) => (
        <label key={key} className="ui-surf-calc-row">
          <span>{field(key)}</span>
          <input
            type="number"
            step="any"
            value={val}
            onChange={(e) =>
              setInputs((prev) => ({
                ...prev,
                [key]: Number(e.target.value) || 0,
              }))
            }
          />
        </label>
      ))}
      <div className="ui-surf-stat">
        <span className="ui-surf-stat-label">
          {t(
            formula === "loan_payment"
              ? "ui.surface.loan"
              : formula === "compound_interest"
                ? "ui.surface.compound"
                : "ui.surface.result",
          )}
        </span>
        <span className="ui-surf-stat-value" data-testid="calc-result">
          {result === null || !Number.isFinite(result)
            ? "—"
            : result.toFixed(2)}
        </span>
      </div>
    </div>
  );
}

function Panels({
  panels,
}: {
  panels: { id: string; title: string; content: ReactNode }[];
}) {
  const [active, setActive] = useState(panels[0]?.id);
  return (
    <div className="ui-surf-stack">
      <div className="ui-surf-tabs">
        {panels.map((p) => (
          <Button
            key={p.id}
            variant="ghost"
            aria-pressed={active === p.id}
            onClick={() => setActive(p.id)}
          >
            {p.title}
          </Button>
        ))}
      </div>
      {panels.map((p) => (
        <div key={p.id} hidden={active !== p.id}>
          {p.content}
        </div>
      ))}
    </div>
  );
}

function SurfaceControl({
  node,
  saved,
  onChange,
}: {
  node: UiNodeSpec;
  saved: unknown;
  onChange?: (value: unknown) => void;
}) {
  const props = node.props ?? {};
  const [local, setLocal] = useState<unknown>(props.value);
  const current = onChange ? (saved ?? props.value) : local;
  const change = onChange ?? setLocal;
  if (node.type === "checklist") {
    const checked = Array.isArray(current) ? current : [];
    const items = (props.items ?? []) as string[];
    return (
      <ul className="ui-surf-tasks">
        {items.map((item) => (
          <li key={item}>
            <label>
              <input
                type="checkbox"
                checked={checked.includes(item)}
                onChange={(e) =>
                  change(
                    e.target.checked
                      ? [...checked, item]
                      : checked.filter((v) => v !== item),
                  )
                }
              />
              <span>{item}</span>
            </label>
          </li>
        ))}
      </ul>
    );
  }
  const options = (props.options ??
    (typeof props.label === "string" ? [props.label] : [])) as string[];
  return (
    <div className="ui-surf-table-tools">
      {options.map((opt) => (
        <Button
          key={opt}
          aria-pressed={current === opt}
          variant="ghost"
          onClick={() => change(opt)}
        >
          {opt}
        </Button>
      ))}
    </div>
  );
}

function renderNode(
  node: UiNodeSpec,
  byId: Map<string, UiNodeSpec>,
  surface: UiSurfaceSpec,
  selection: unknown,
  selections: UiSurfaceViewProps["selections"],
  onAction?: (actionId: string, payload: Record<string, unknown>) => void,
): ReactNode {
  const children = (node.children ?? [])
    .map((id) => byId.get(id))
    .filter((n): n is UiNodeSpec => n !== undefined)
    .map((child) => (
      <div key={child.id}>
        {renderNode(child, byId, surface, selection, selections, onAction)}
      </div>
    ));

  switch (node.type) {
    case "stack":
      return (
        <div
          className={
            node.props?.direction === "horizontal"
              ? "ui-surf-table-tools"
              : "ui-surf-stack"
          }
        >
          {children}
        </div>
      );
    case "grid":
      return <div className="ui-surf-grid">{children}</div>;
    case "card":
      return (
        <div className="ui-surf-card">
          {typeof node.props?.title === "string" && (
            <h4 className="ui-surf-title">{node.props.title}</h4>
          )}
          {children}
        </div>
      );
    case "text":
      return (
        <p className="ui-surf-fallback">{String(node.props?.text ?? "")}</p>
      );
    case "stat":
      return (
        <div className="ui-surf-stat">
          <span className="ui-surf-stat-label">
            {String(node.props?.label ?? "")}
          </span>
          <span className="ui-surf-stat-value">
            {String(node.props?.value ?? "")}
          </span>
        </div>
      );
    case "badge":
      return (
        <span className="ui-surf-badge">{String(node.props?.label ?? "")}</span>
      );
    case "table":
      return <LocalTable node={node} data={surface.data} />;
    case "calculator":
      return <LocalCalculator node={node} />;
    case "choice":
    case "checklist": {
      const id =
        typeof node.props?.action_id === "string"
          ? node.props.action_id
          : node.id;
      const kind = surface.actions?.find((a) => a.id === id)?.kind;
      const local =
        surface.actions !== undefined && (!kind || kind === "local");
      return (
        <SurfaceControl
          node={node}
          saved={selections ? selections[id]?.value : selection}
          onChange={
            local || !onAction ? undefined : (value) => onAction(id, { value })
          }
        />
      );
    }
    case "disclosure":
      return (
        <details className="ui-surf-card">
          <summary>{String(node.props?.label ?? node.id)}</summary>
          {children}
        </details>
      );
    case "tabs":
      return (
        <Panels
          panels={children.map((content, i) => {
            const id = node.children?.[i] ?? "";
            const props = byId.get(id)?.props;
            return {
              id,
              title: String(props?.title ?? props?.label ?? id),
              content,
            };
          })}
        />
      );
    case "chart": {
      const values = surfaceData(surface.data, node.props?.data_ref);
      const labels = node.props?.labels;
      const summary =
        typeof node.props?.summary === "string"
          ? node.props.summary
          : surface.fallback_text;
      if (
        !values.length ||
        !values.every(Number.isFinite) ||
        !Array.isArray(labels) ||
        labels.length !== values.length ||
        !labels.every((label) => typeof label === "string")
      )
        return (
          <>
            {summary && <p>{summary}</p>}
            {children}
          </>
        );
      const code = JSON.stringify({
        tooltip: { trigger: "axis" },
        xAxis: { type: "category", data: labels },
        yAxis: { type: "value" },
        series: [
          { type: node.props?.type === "line" ? "line" : "bar", data: values },
        ],
      });
      return (
        <div className="md">
          <Diagram kind="chart" lang="chart" code={code} />
          {summary && <p>{summary}</p>}
          {children}
        </div>
      );
    }
    case "evidence": {
      const labels = [
        ...new Set(
          surface.source_refs?.map((ref) => ref.label.trim()).filter(Boolean),
        ),
      ];
      return (
        <div className="ui-surf-stack">
          {typeof node.props?.summary === "string" && (
            <p>{node.props.summary}</p>
          )}
          {labels.length > 0 ? (
            <ul className="ui-surf-sources">
              {labels.map((label) => (
                <li key={label}>{label}</li>
              ))}
            </ul>
          ) : (
            !children.length &&
            !node.props?.summary && <p>{surface.fallback_text}</p>
          )}
          {children}
        </div>
      );
    }
    default: {
      const _exhaustive: never = node.type;
      return _exhaustive;
    }
  }
}

/** Native validated UI surface renderer with local zero-LLM interactions (M4 U-4, U-6). */
export function UiSurfaceView({
  spec,
  fallbackText,
  selection,
  selections,
  onAction,
}: UiSurfaceViewProps) {
  const valid = useMemo(() => validateSurfaceClient(spec), [spec]);
  if (!valid) {
    return (
      <div className="ui-surf" data-testid="ui-surface-fallback">
        <p className="ui-surf-fallback">{fallbackText ?? ""}</p>
      </div>
    );
  }
  const byId = new Map<string, UiNodeSpec>(valid.nodes.map((n) => [n.id, n]));
  const root = byId.get(valid.root);
  if (!root) {
    return (
      <div className="ui-surf" data-testid="ui-surface-fallback">
        <p className="ui-surf-fallback">{valid.fallback_text}</p>
      </div>
    );
  }
  return (
    <section className="ui-surf" data-testid={`ui-surface-${valid.surface_id}`}>
      <header className="ui-surf-head">
        <h3 className="ui-surf-title">{valid.title}</h3>
        <span className="ui-surf-badge">v{valid.revision}</span>
      </header>
      {renderNode(root, byId, valid, selection, selections, onAction)}
    </section>
  );
}

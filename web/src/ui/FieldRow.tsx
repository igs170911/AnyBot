import type { ReactNode } from "react";
import "./parts.css";

/**
 * One setting: the label at the left (200px, above the control on a phone),
 * the control at the right. `mode` greys the label when the value follows the
 * default, and bolds it with a dot when this one set it itself. `hint` is one
 * grey line under the label, for a name that does not say what it does.
 */
export function FieldRow({
  label,
  mode = "plain",
  stacked,
  hint,
  children,
}: {
  label: string;
  hint?: string;
  mode?: "plain" | "inherit" | "own";
  /** Label above, control full width: for forms inside a dialog. */
  stacked?: boolean;
  children: ReactNode;
}) {
  const name = (
    <span className="ui-field-label">
      {mode === "own" ? <i aria-hidden="true" /> : null}
      {label}
    </span>
  );
  return (
    <div className={`ui-field-row ${mode}${stacked ? " stacked" : ""}`}>
      {hint ? (
        <div className="ui-field-name">
          {name}
          <span className="ui-field-hint">{hint}</span>
        </div>
      ) : (
        name
      )}
      <div className="ui-field-control">{children}</div>
    </div>
  );
}

import type { ReactNode } from "react";
import "./parts.css";

/** A white card with a title (no icon), at most one line of help, and one action at the right of the title. */
export function Section({
  title,
  hint,
  action,
  children,
}: {
  title: string;
  hint?: string;
  action?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <section className="ui-section">
      <header className="ui-section-head">
        <h2>{title}</h2>
        {action}
      </header>
      {hint ? <p className="ui-section-hint">{hint}</p> : null}
      {children}
    </section>
  );
}

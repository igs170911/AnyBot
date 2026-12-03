import type { ReactNode } from "react";
import "./parts.css";

/** A white card with a title (no icon), at most one line of help, and one action at the right of the title. */
export function Section({
  title,
  label,
  hint,
  action,
  children,
}: {
  title: string;
  /** The accessible name of the card, when it is not the title. */
  label?: string;
  hint?: string;
  action?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <section className="ui-section" aria-label={label}>
      <header className="ui-section-head">
        <h2>{title}</h2>
        {action}
      </header>
      {hint ? <p className="ui-section-hint">{hint}</p> : null}
      {children}
    </section>
  );
}

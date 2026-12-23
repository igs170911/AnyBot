import type { ReactNode } from "react";
import "./parts.css";
import "./sectionList.css";

/**
 * A titled block. `card`: a white card with the title inside. `list`: the title sits above a card of
 * rows that a thin line sets apart; `attention` is the same with a yellow edge (it waits for the
 * person). No icon, at most one line of help, and one action at the right of the title.
 */
export function Section({
  title,
  label,
  hint,
  action,
  look = "card",
  children,
}: {
  title: string;
  /** The accessible name of the card, when it is not the title. */
  label?: string;
  hint?: string;
  action?: ReactNode;
  look?: "card" | "list" | "attention";
  children?: ReactNode;
}) {
  const card = look === "card";
  return (
    <section
      className={card ? "ui-section" : `ui-section list ${look}`}
      aria-label={label}
    >
      <header className="ui-section-head">
        <h2>{title}</h2>
        {action}
      </header>
      {hint ? <p className="ui-section-hint">{hint}</p> : null}
      {card ? children : <div className="ui-section-panel">{children}</div>}
    </section>
  );
}

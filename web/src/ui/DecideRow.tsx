import type { ReactNode } from "react";
import { ListRow } from "./ListRow";
import "./decideRow.css";

/**
 * One thing that waits for the person, in a list of them: what is asked, who asks it, and the
 * buttons (`answers`) at the right; on a phone they get a line of their own, below. `children` is
 * what has to be read before pressing one, or answers that need the whole width.
 */
export function DecideRow({
  lead,
  title,
  meta,
  href,
  label,
  answers,
  children,
}: {
  lead?: ReactNode;
  title: string;
  meta: (string | undefined | false)[];
  /** Where the whole story is. */
  href: string;
  /** The accessible name of the row. */
  label?: string;
  answers?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <section className="ui-decide" aria-label={label ?? title}>
      <ListRow lead={lead} title={title} whole meta={meta} href={href} />
      {children ? <div className="ui-decide-body">{children}</div> : null}
      {answers ? <div className="ui-decide-do">{answers}</div> : null}
    </section>
  );
}

/** Answers side by side, as wide as their words; `open` leads to the conversation. */
export function DecideChoices(props: {
  items: { key: string; text: string }[];
  onPick: (index: number) => void;
  children?: ReactNode;
}) {
  return (
    <div className="ui-decide-choices">
      {props.items.map((c, i) => (
        <button
          key={c.key}
          type="button"
          className="btn"
          onClick={() => props.onPick(i)}
        >
          {c.text}
        </button>
      ))}
      {props.children}
    </div>
  );
}

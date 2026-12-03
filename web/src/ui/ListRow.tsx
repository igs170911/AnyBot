import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import "./parts.css";

/**
 * One item of a list: a 20px icon (or a 32px avatar passed as `lead`), the
 * title with one grey line of facts, then status, time and `actions`
 * (a RowActions). The facts are joined with 「 · 」.
 */
export function ListRow({
  icon: Icon,
  lead,
  title,
  meta,
  status,
  time,
  actions,
  href,
  expanded,
  onToggle,
}: {
  icon?: LucideIcon;
  lead?: ReactNode;
  title: string;
  meta?: (string | undefined | false)[];
  status?: ReactNode;
  time?: string;
  actions?: ReactNode;
  href?: string;
  /** With `onToggle`: the text is a button that opens or closes something below the row. */
  expanded?: boolean;
  onToggle?: () => void;
}) {
  const facts = (meta ?? []).filter(Boolean).join(" · ");
  const text = (
    <>
      <b className="ui-list-title">{title}</b>
      {facts ? <span className="ui-list-meta">{facts}</span> : null}
    </>
  );
  return (
    <div className="ui-list-row">
      {lead ? (
        <span className="ui-list-lead">{lead}</span>
      ) : Icon ? (
        <Icon size={20} aria-hidden="true" className="ui-list-icon" />
      ) : null}
      {onToggle ? (
        <button
          type="button"
          className="ui-list-text"
          aria-expanded={expanded}
          onClick={onToggle}
        >
          {text}
        </button>
      ) : href ? (
        <a className="ui-list-text" href={href}>
          {text}
        </a>
      ) : (
        <span className="ui-list-text">{text}</span>
      )}
      {status}
      {time ? <time className="ui-list-time">{time}</time> : null}
      {actions}
    </div>
  );
}

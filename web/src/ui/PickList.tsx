import type { ReactNode } from "react";
import { RowButton } from "./RowButton";
import "./pickList.css";

/**
 * Pick one row of a short list and confirm with a button elsewhere (the
 * days in 「還原」): one framed list, rows split by thin lines, a dot that
 * fills for the picked row, something small at the right. `extra` is a last
 * row that does something else (for example 「上傳備份檔…」). To answer a
 * question with one press, use `ChoiceList`.
 */
export function PickList({
  label,
  items,
  picked,
  onPick,
  extra,
}: {
  label: string;
  items: { key: string; text: ReactNode; side?: ReactNode }[];
  picked: string | null;
  onPick: (key: string) => void;
  extra?: ReactNode;
}) {
  return (
    <div className="ui-pick" role="radiogroup" aria-label={label}>
      {items.map((it) => (
        <RowButton
          key={it.key}
          className={`ui-pick-row${picked === it.key ? " on" : ""}`}
          role="radio"
          aria-checked={picked === it.key}
          onClick={() => onPick(it.key)}
        >
          <i className="ui-pick-dot" aria-hidden="true" />
          <span className="ui-pick-text">{it.text}</span>
          {it.side ? <span className="ui-pick-side">{it.side}</span> : null}
        </RowButton>
      ))}
      {extra ? <div className="ui-pick-extra">{extra}</div> : null}
    </div>
  );
}

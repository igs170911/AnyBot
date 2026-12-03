import { type ReactNode, useEffect } from "react";
import { RowButton } from "./RowButton";
import "./choiceList.css";

/** Typing in a box, or holding a modifier, is not a choice. */
function typing(e: KeyboardEvent): boolean {
  if (e.ctrlKey || e.metaKey || e.altKey) return true;
  const el = e.target;
  if (!(el instanceof HTMLElement)) return false;
  return (
    el.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName)
  );
}

/**
 * Pick one answer: one full-width row each, numbered; the number keys 1 to 9
 * choose when no box has the focus (docs/UI.md 第三節).
 */
export function ChoiceList({
  label,
  items,
  onPick,
}: {
  label: string;
  items: { key: string; text: ReactNode }[];
  onPick: (index: number) => void;
}) {
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const n = Number(e.key);
      if (!Number.isInteger(n) || n < 1 || n > 9 || typing(e)) return;
      if (n <= items.length) {
        e.preventDefault();
        onPick(n - 1);
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [items.length, onPick]);
  return (
    <fieldset className="ui-choices" aria-label={label}>
      {items.map((c, i) => (
        <RowButton key={c.key} className="ui-choice" onClick={() => onPick(i)}>
          <span className="ui-choice-n" aria-hidden="true">
            {i + 1}
          </span>
          <span className="ui-choice-text">{c.text}</span>
        </RowButton>
      ))}
    </fieldset>
  );
}

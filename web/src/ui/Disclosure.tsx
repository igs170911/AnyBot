import { ChevronDown, ChevronRight } from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import "./parts.css";

/** Tucked-away advanced things: a grey title with 「›」 that turns to 「⌄」 when open. Not a `<details>`. */
export function Disclosure({
  title,
  mark,
  defaultOpen = false,
  children,
}: {
  title: string;
  /** Shown after the title even while closed, like the `Dot` of a new version inside. */
  mark?: ReactNode;
  defaultOpen?: boolean;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(defaultOpen);
  const id = useId();
  const Chevron = open ? ChevronDown : ChevronRight;
  return (
    <div className="ui-disclosure">
      <button
        type="button"
        className="ui-disclosure-btn"
        aria-expanded={open}
        aria-controls={id}
        onClick={() => setOpen(!open)}
      >
        <Chevron size={16} aria-hidden="true" />
        {title}
        {mark}
      </button>
      {open ? (
        <div id={id} className="ui-disclosure-body">
          {children}
        </div>
      ) : null}
    </div>
  );
}

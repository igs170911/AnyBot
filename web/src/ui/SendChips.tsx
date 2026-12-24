import { useState } from "react";
import { RowButton } from "./RowButton";
import "./sendChips.css";

/** Things to say, one button each: a press sends its text as if it were typed. One press is enough, so the rest go quiet. */
export function SendChips(props: {
  items: string[];
  send: (text: string) => void;
  /** What the group is, for a screen reader. */
  label?: string;
}) {
  const [sent, setSent] = useState(false);
  return (
    <fieldset className="send-chips" aria-label={props.label} disabled={sent}>
      {props.items.map((s) => (
        <RowButton
          key={s}
          onClick={() => {
            setSent(true);
            props.send(s);
          }}
        >
          {s}
        </RowButton>
      ))}
    </fieldset>
  );
}

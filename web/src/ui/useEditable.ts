/** The text of a field that saves on its own: it follows the saved value, except over words typed since. */
import { useState } from "react";

export type Editable = {
  text: string;
  type: (text: string) => void;
  /** The text as it is now was handed in to be saved. */
  sent: (text: string) => void;
};

export function useEditable(saved: string): Editable {
  const [text, setText] = useState(saved);
  // handed in and not answered yet: until then the answer to an older save is not shown
  const [waiting, setWaiting] = useState<string | null>(null);
  const [was, setWas] = useState(saved);
  if (saved !== was) {
    setWas(saved);
    if (waiting === null) {
      if (text === was) setText(saved);
    } else if (waiting.trim() === saved.trim()) {
      setWaiting(null);
      if (text === waiting) setText(saved);
    }
  }
  return {
    text,
    type: setText,
    sent: (t) => {
      setText(t);
      setWaiting(t);
    },
  };
}

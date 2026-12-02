import { Check, Copy } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import { copyText } from "../../lib/clipboard";

/** A small "copy" button: the icon turns into a check for 1.5 seconds. */
export function CopyButton(props: {
  /** Called when pressed; returns the text to put on the clipboard. */
  getText: () => string;
  className?: string;
  label?: string;
}) {
  const t = useT();
  const [done, setDone] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const press = () => {
    void copyText(props.getText()).then((ok) => {
      if (!ok) return;
      setDone(true);
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setDone(false), 1500);
    });
  };
  const label = props.label ?? t("ui.md.copy");
  return (
    <button
      type="button"
      className={`md-copy ${props.className ?? ""}`}
      aria-label={label}
      onClick={press}
    >
      {done ? <Check size={13} /> : <Copy size={13} />}
      <span>{done ? t("ui.md.copied") : label}</span>
    </button>
  );
}

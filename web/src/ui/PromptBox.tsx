import { ArrowUp } from "lucide-react";
import { type ReactNode, useLayoutEffect, useRef } from "react";
import { isEnter } from "../lib/ime";
import { Button } from "./Button";
import "./promptBox.css";

/** Characters that surely fit in one line of a phone, next to who does it. */
const ONE_LINE = 10;

/**
 * A box to say what should be done, in one frame: the words, what goes with them at the lower left
 * (`children`, e.g. who does it) and the send button. Enter sends, Shift+Enter starts a new line.
 * On a phone it is one line.
 */
export function PromptBox({
  label,
  send,
  value,
  onChange,
  onSend,
  busy = false,
  children,
}: {
  /** What the box asks; also its placeholder. */
  label: string;
  /** The name of the send button. */
  send: string;
  value: string;
  onChange: (v: string) => void;
  onSend: () => void;
  busy?: boolean;
  children?: ReactNode;
}) {
  const words = useRef<HTMLTextAreaElement>(null);
  // as tall as what is in it, typed or put there
  useLayoutEffect(() => {
    const box = words.current;
    if (!box) return;
    box.style.height = "auto";
    if (value) box.style.height = `${box.scrollHeight}px`;
  }, [value]);
  // on a phone what does not fit beside the rest takes the whole width
  const tall = value.length > ONE_LINE || value.includes("\n");
  const ready = value.trim() !== "" && !busy;
  return (
    <form
      className={tall ? "ui-prompt tall" : "ui-prompt"}
      aria-label={label}
      onSubmit={(e) => {
        e.preventDefault();
        if (ready) onSend();
      }}
    >
      <textarea
        ref={words}
        aria-label={label}
        placeholder={label}
        rows={1}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (!isEnter(e) || e.shiftKey) return;
          e.preventDefault();
          if (ready) onSend();
        }}
      />
      <span className="ui-prompt-with">{children}</span>
      <Button
        type="submit"
        variant="primary"
        className="ui-prompt-send"
        aria-label={send}
        title={send}
        disabled={!ready}
      >
        <ArrowUp size={18} aria-hidden="true" />
      </Button>
    </form>
  );
}

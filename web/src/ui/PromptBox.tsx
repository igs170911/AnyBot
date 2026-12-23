import { ArrowUp } from "lucide-react";
import type { ReactNode } from "react";
import { isEnter } from "../lib/ime";
import { Button } from "./Button";
import "./promptBox.css";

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
  const ready = value.trim() !== "" && !busy;
  return (
    <form
      className="ui-prompt"
      aria-label={label}
      onSubmit={(e) => {
        e.preventDefault();
        if (ready) onSend();
      }}
    >
      <textarea
        aria-label={label}
        placeholder={label}
        rows={1}
        value={value}
        onChange={(e) => {
          e.target.style.height = "auto";
          e.target.style.height = `${e.target.scrollHeight}px`;
          onChange(e.target.value);
        }}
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

import { ArrowUp, ChevronDown, Clock, Square } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { t, useT } from "../../i18n";
import { isEscape } from "../../lib/ime";
import { Button } from "../../ui/Button";
import { MENU, MenuItem } from "../../ui/Menu";
import { RowButton } from "../../ui/RowButton";
import { usePlacement } from "../../ui/usePlacement";

/** How long a finger must stay on the send button to wait for the turn instead (ms). */
export const LONG_PRESS_MS = 500;

type Mode = "queue" | "now";

/**
 * The buttons at the right of the input. While the Bot works and there is
 * text, the send button interjects at once and a small arrow beside it offers
 * waiting for the turn to end instead (a long press on a touch screen does the
 * same); the stop button is always there.
 */
export function SendButtons(props: {
  running: boolean;
  has: boolean;
  /** The Bot asked something and the text is the answer: one button that says so. */
  answering?: boolean;
  onSend: (mode: Mode) => void;
  onStop: () => void;
}) {
  useT();
  const { running, has, onSend, onStop } = props;
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  const timer = useRef<number | undefined>(undefined);
  const long = useRef(false);
  // beside the arrow, never above it: that is where the queued line's 「取消」 sits
  const pop = usePlacement<HTMLSpanElement>(open, box, { side: "left" });

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false);
    };
    const esc = (e: KeyboardEvent) => isEscape(e) && setOpen(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);

  const answering = has && props.answering === true;
  const interjecting = running && has && !answering;
  const press = (e: React.PointerEvent) => {
    long.current = false;
    if (!interjecting || e.pointerType === "mouse") return;
    timer.current = window.setTimeout(() => {
      long.current = true;
      onSend("queue");
    }, LONG_PRESS_MS);
  };
  const release = () => window.clearTimeout(timer.current);

  return (
    <>
      {answering ? (
        <Button size="sm" variant="primary" onClick={() => onSend("now")}>
          {t("chat.composer.answer")}
        </Button>
      ) : null}
      {interjecting ? (
        <span ref={box} className="send-split">
          <RowButton
            className="round"
            aria-label={t("chat.composer.interject")}
            title={t("chat.composer.interject")}
            onPointerDown={press}
            onPointerUp={release}
            onPointerLeave={release}
            onClick={() => {
              if (!long.current) onSend("now");
            }}
          >
            <ArrowUp size={18} />
          </RowButton>
          <RowButton
            className="send-more"
            aria-label={t("chat.composer.moreWays")}
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            <ChevronDown size={14} />
          </RowButton>
          {open ? (
            <span className={`send-pop ${MENU}`} role="menu" ref={pop}>
              <MenuItem
                icon={Clock}
                label={t("chat.composer.afterTurn")}
                onSelect={() => {
                  setOpen(false);
                  onSend("queue");
                }}
              />
            </span>
          ) : null}
        </span>
      ) : null}
      {running ? (
        <RowButton
          className="round dark"
          aria-label={t("chat.composer.stop")}
          onClick={onStop}
        >
          <Square size={14} fill="currentColor" />
        </RowButton>
      ) : (
        <RowButton
          className={`round${has ? " dark" : ""}`}
          aria-label={t("chat.composer.send")}
          disabled={!has}
          onClick={() => onSend("queue")}
        >
          <ArrowUp size={18} />
        </RowButton>
      )}
    </>
  );
}

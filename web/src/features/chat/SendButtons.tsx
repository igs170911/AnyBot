import { ArrowUp, ChevronDown, Square, Zap } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { t, useT } from "../../i18n";
import { usePlacement } from "../../ui/usePlacement";

/** How long a finger must stay on the send button to interject (ms). */
export const LONG_PRESS_MS = 500;

type Mode = "queue" | "now";

/**
 * The buttons at the right of the input. While the Bot works and there is
 * text, the send button has a small arrow beside it with "立刻插話" (a long
 * press on a touch screen does the same); the stop button is always there.
 */
export function SendButtons(props: {
  running: boolean;
  has: boolean;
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
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);

  const interjecting = running && has;
  const press = (e: React.PointerEvent) => {
    long.current = false;
    if (!interjecting || e.pointerType === "mouse") return;
    timer.current = window.setTimeout(() => {
      long.current = true;
      onSend("now");
    }, LONG_PRESS_MS);
  };
  const release = () => window.clearTimeout(timer.current);

  return (
    <>
      {interjecting ? (
        <span ref={box} className="send-split">
          <button
            type="button"
            className="round"
            aria-label={t("chat.composer.send")}
            onPointerDown={press}
            onPointerUp={release}
            onPointerLeave={release}
            onClick={() => {
              if (!long.current) onSend("queue");
            }}
          >
            <ArrowUp size={18} />
          </button>
          <button
            type="button"
            className="send-more"
            aria-label={t("chat.composer.moreWays")}
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            <ChevronDown size={14} />
          </button>
          {open ? (
            <span className="composer-pop send-pop" role="menu" ref={pop}>
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setOpen(false);
                  onSend("now");
                }}
              >
                <Zap size={14} />
                {t("chat.composer.interject")}
              </button>
            </span>
          ) : null}
        </span>
      ) : null}
      {running ? (
        <button
          type="button"
          className="round dark"
          aria-label={t("chat.composer.stop")}
          onClick={onStop}
        >
          <Square size={14} fill="currentColor" />
        </button>
      ) : (
        <button
          type="button"
          className={`round${has ? " dark" : ""}`}
          aria-label={t("chat.composer.send")}
          disabled={!has}
          onClick={() => onSend("queue")}
        >
          <ArrowUp size={18} />
        </button>
      )}
    </>
  );
}

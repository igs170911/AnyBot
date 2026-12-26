import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useT } from "../../i18n";
import { isEscape } from "../../lib/ime";
import { type ContextInfo, loopApi } from "../../lib/loopApi";
import { Button } from "../../ui/Button";
import { reasonOf } from "../../ui/toastStore";
import { usePlacement } from "../../ui/usePlacement";
import "./loop.css";
import { RowButton } from "../../ui/RowButton";

/** How full it is: ok, getting long (the summary starts), or at the model's limit. */
export function levelOf(i: ContextInfo): "ok" | "long" | "full" {
  if (i.percent >= i.full_pct) return "full";
  return i.percent >= i.start_pct ? "long" : "ok";
}

/** The header slot the chip goes into (App puts it before the ⚙). */
export const CONTEXT_SLOT = "chat-head-extra";

/** A small ring that fills with the percentage. */
function Ring({ percent }: { percent: number }) {
  const r = 6;
  const c = 2 * Math.PI * r;
  const p = Math.min(100, Math.max(0, percent));
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
      <circle className="ctx-ring-bg" cx="8" cy="8" r={r} />
      <circle
        className="ctx-ring"
        cx="8"
        cy="8"
        r={r}
        strokeDasharray={`${(p / 100) * c} ${c}`}
        transform="rotate(-90 8 8)"
      />
    </svg>
  );
}

/**
 * 「對話長度」 (FR-loop-13) as a small gauge in the chat header; it opens a
 * panel with the bar, what happens at which point, and 「整理對話」.
 * `refresh` changes whenever the length may have changed.
 */
export function ContextChip(props: {
  threadId: number;
  refresh: string;
  /** A turn is running; the summary then waits. */
  busy: boolean;
}) {
  const { threadId, refresh, busy } = props;
  const t = useT();
  const [info, setInfo] = useState<ContextInfo | null>(null);
  const [open, setOpen] = useState(false);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState("");
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  const anchor = useRef<HTMLButtonElement>(null);
  const pop = usePlacement<HTMLDivElement>(open, anchor, { align: "end" });
  // the header is drawn for each conversation too: look the slot up again
  useEffect(() => {
    void threadId;
    setSlot(document.getElementById(CONTEXT_SLOT));
  }, [threadId]);
  useEffect(() => {
    let alive = true;
    loopApi
      .context(threadId, refresh)
      .then((i) => alive && setInfo(i))
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [threadId, refresh]);
  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => {
      const n = e.target as Node;
      if (!pop.current?.contains(n) && !anchor.current?.contains(n))
        setOpen(false);
    };
    const esc = (e: KeyboardEvent) => isEscape(e) && setOpen(false);
    document.addEventListener("pointerdown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("pointerdown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open, pop]);
  if (!info || !slot) return null;
  const summarize = async () => {
    setWorking(true);
    setError("");
    try {
      await loopApi.summarize(threadId);
      setInfo(await loopApi.context(threadId));
    } catch (e) {
      setError(reasonOf(e));
    } finally {
      setWorking(false);
    }
  };
  const label = `${t("chat.context.label")} ${info.percent}%`;
  return createPortal(
    <span className="ctx" data-level={levelOf(info)}>
      <RowButton
        className="ctx-chip"
        ref={anchor}
        aria-label={label}
        title={label}
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <Ring percent={info.percent} />
        <span className="ctx-pct">
          <span className="ctx-word">{t("chat.context.short")} </span>
          {info.percent}%
        </span>
      </RowButton>
      {open ? (
        <div ref={pop} className="ctx-pop" role="dialog" aria-label={label}>
          <div className="ctx-head">
            <b>{t("chat.context.label")}</b>
            <span>{t("chat.context.used", { pct: info.percent })}</span>
          </div>
          <div className="ctx-meter" aria-hidden="true">
            <i style={{ width: `${Math.min(100, info.percent)}%` }} />
          </div>
          <p className="ctx-note">
            {t("chat.context.detail", {
              tokens: info.tokens.toLocaleString(),
              window: info.window.toLocaleString(),
            })}
          </p>
          <p className="ctx-note">
            {info.own
              ? t("chat.context.own")
              : t("chat.context.explain", {
                  start: info.start_pct,
                  stop: info.stop_pct,
                })}
          </p>
          {info.summarized && !info.own ? (
            <p className="ctx-note">{t("chat.context.done")}</p>
          ) : null}
          {error ? (
            <p className="ctx-error" role="alert">
              {error}
            </p>
          ) : null}
          {info.own ? null : (
            <Button
              size="sm"
              disabled={busy || working}
              onClick={summarize}
              className="ctx-go"
            >
              {working
                ? t("chat.context.working")
                : t("chat.context.summarize")}
            </Button>
          )}
        </div>
      ) : null}
    </span>,
    slot,
  );
}

import { useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import { activityApi, type FileView } from "../../lib/activityApi";
import { whenText } from "../../lib/activityState";
import { isEscape } from "../../lib/ime";
import { usePlacement } from "../usePlacement";
import { Ticks } from "./fileBits";

/** ✓ / ✓✓ on a file; a click lists which devices opened it and when. */
export function TickButton({ id, viewed }: { id: string; viewed: boolean }) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const [views, setViews] = useState<FileView[] | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const pop = usePlacement<HTMLDivElement>(open, button, {
    side: "above",
    align: "end",
  });
  useEffect(() => {
    if (!open) return;
    let live = true;
    activityApi
      .file(id)
      .then((r) => live && setViews(r.views))
      .catch(() => live && setViews([]));
    return () => {
      live = false;
    };
  }, [open, id]);
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      const n = e.target;
      if (
        n instanceof Node &&
        !pop.current?.contains(n) &&
        !button.current?.contains(n)
      )
        setOpen(false);
    };
    const esc = (e: KeyboardEvent) => isEscape(e) && setOpen(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open, pop]);
  return (
    <>
      <button
        type="button"
        ref={button}
        className="ticks"
        aria-label={viewed ? t("outputs.seen") : t("outputs.sent")}
        aria-expanded={open}
        onClick={(e) => {
          e.stopPropagation();
          setOpen(!open);
        }}
      >
        <Ticks viewed={viewed} />
      </button>
      {open ? (
        <div
          className="views-pop"
          ref={pop}
          role="dialog"
          aria-label={t("outputs.seenBy")}
        >
          {views === null ? (
            <span className="sub">{t("outputs.preview.loading")}</span>
          ) : views.length === 0 ? (
            <span className="sub">{t("outputs.notSeen")}</span>
          ) : (
            <ul>
              {views.map((v) => (
                <li key={v.device}>
                  <b>{v.device}</b>
                  <span className="sub">{whenText(v.at_ms, Date.now())}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
      ) : null}
    </>
  );
}

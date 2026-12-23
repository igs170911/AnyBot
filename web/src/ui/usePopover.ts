import { useEffect, useRef, useState } from "react";
import { isEscape } from "../lib/ime";
import type { Align, Side } from "./usePlacement";
import { usePlacement } from "./usePlacement";

/** How long after opening a scroll is taken as the one that was already going. */
export const SETTLE_MS = 150;

/** What comes before a scroll the person makes (dragging the bar is a click outside, which closes anyway). */
const HANDS = ["wheel", "touchmove", "keydown"] as const;

/**
 * Open/closed state of a small menu; it closes on an outside click or Escape.
 * `ref` goes on the element the menu hangs from (it also counts as "inside"
 * for the outside click), `popRef` on the menu itself.
 */
export function usePopover<T extends HTMLElement = HTMLDivElement>(
  opts: { align?: Align; side?: Side } = { align: "end" },
) {
  const [open, setOpen] = useState(false);
  const ref = useRef<T>(null);
  const popRef = usePlacement(open, ref, opts);
  useEffect(() => {
    if (!open) return;
    // only a scroll that moves the anchor closes the menu: the menu scrolling
    // inside itself, or another area scrolling (the chat following a reply),
    // must not
    // a scroll that was already under way when the menu opened (the rail
    // scrolled the row into view, a fling still settling) lands a frame
    // later: ignore the first moments
    const openedAt = performance.now();
    // a list also scrolls by itself, when a Bot that starts working goes to the
    // top: the menu then follows its button, only the person's own scroll closes it
    let byHand = false;
    const hand = () => {
      byHand = true;
    };
    const shut = (e: Event) => {
      if (!byHand || performance.now() - openedAt < SETTLE_MS) return;
      const target = e.target as Node;
      if (popRef.current?.contains(target)) return;
      const anchor = ref.current;
      if (target === document || (anchor && target.contains(anchor))) {
        setOpen(false);
      }
    };
    for (const kind of HANDS) window.addEventListener(kind, hand, true);
    window.addEventListener("scroll", shut, true);
    const away = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) setOpen(false);
    };
    const esc = (e: KeyboardEvent) => {
      if (isEscape(e)) setOpen(false);
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      for (const kind of HANDS) window.removeEventListener(kind, hand, true);
      window.removeEventListener("scroll", shut, true);
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open, popRef]);
  return { open, setOpen, ref, popRef };
}

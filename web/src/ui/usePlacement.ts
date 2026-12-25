import { type RefObject, useLayoutEffect, useRef } from "react";
import { seenHeight } from "../lib/keyboard";
import { computePlacement, type PlacementOptions } from "./placement";

export type { Align, Side } from "./placement";

/**
 * The one way to position a popover, menu or picker (AGENTS.md: no popover
 * places itself with its own CSS). Put the returned ref on the popover and
 * pass the element that opened it as `anchor`. The popover becomes
 * `position: fixed`, keeps 12px from the window's edges, flips above or
 * below, slides sideways, and scrolls inside when it is taller than the room
 * (`scroll: false` leaves the overflow to the popover's own CSS).
 */
export function usePlacement<T extends HTMLElement = HTMLDivElement>(
  open: boolean,
  anchor: RefObject<HTMLElement | null>,
  opts: PlacementOptions & { scroll?: boolean } = {},
): RefObject<T | null> {
  const pop = useRef<T>(null);
  const { side, align, gap, edge, scroll = true } = opts;
  useLayoutEffect(() => {
    const el = pop.current;
    const from = anchor.current;
    if (!open || !el || !from) return;
    const place = () => {
      const s = el.style;
      s.position = "fixed";
      s.right = "auto";
      s.bottom = "auto";
      s.margin = "0";
      s.maxHeight = "";
      s.maxWidth = "";
      s.left = "0";
      s.top = "0";
      const a = from.getBoundingClientRect();
      // layout size: the open animation scales the box, and a scaled
      // measure would place it up to 4px too far out
      const p = { width: el.offsetWidth, height: el.offsetHeight };
      const put = computePlacement(
        a,
        p,
        { width: window.innerWidth, height: seenHeight() },
        { side, align, gap, edge },
      );
      s.left = `${put.left}px`;
      s.top = `${put.top}px`;
      // the popover's own CSS cap stays unless the room is smaller
      if (put.maxHeight < p.height) s.maxHeight = `${put.maxHeight}px`;
      if (put.maxWidth < p.width) s.maxWidth = `${put.maxWidth}px`;
      if (scroll) s.overflowY = "auto";
      el.dataset.side = put.side;
    };
    place();
    const again = (e: Event) => {
      if (e.target instanceof Node && el.contains(e.target)) return;
      place();
    };
    window.addEventListener("resize", place);
    // the phone's keyboard opened or closed under it
    window.visualViewport?.addEventListener("resize", place);
    window.addEventListener("scroll", again, true);
    const watch = new ResizeObserver(place);
    watch.observe(el);
    return () => {
      window.removeEventListener("resize", place);
      window.visualViewport?.removeEventListener("resize", place);
      window.removeEventListener("scroll", again, true);
      watch.disconnect();
    };
  }, [open, anchor, side, align, gap, edge, scroll]);
  return pop;
}

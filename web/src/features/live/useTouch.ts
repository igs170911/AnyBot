import { type RefObject, useEffect, useRef, useState } from "react";
import type { LiveInput, LivePoint } from "../../lib/liveInput";

/** What the next touch on the picture does; after one it is a plain press again. */
export type TouchAct = "tap" | "double" | "right" | "drag";

/** A finger that stays this long presses the right button. */
const LONG_MS = 500;
/** A finger that moved less than this is still a tap. */
const SLIP_PX = 10;
/** How far the button of the pad enlarges the picture, and how far two fingers can. */
export const ZOOMED = 2.5;
const ZOOM_MAX = 5;

export type Hand = {
  act: TouchAct;
  setAct: (act: TouchAct) => void;
  zoom: number;
  setZoom: (zoom: number) => void;
  /** Where the person touched last: what the scroll buttons of the pad scroll. */
  spot: RefObject<LivePoint | null>;
};

export function useHand(): Hand {
  const [act, setAct] = useState<TouchAct>("tap");
  const [zoom, setZoom] = useState(1);
  const spot = useRef<LivePoint | null>(null);
  return { act, setAct, zoom, setZoom, spot };
}

const span = (a: Touch, b: Touch) =>
  Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);

type Pinch = { apart: number; zoom: number };

/**
 * Fingers on the picture: a tap presses, a finger that stays presses the right button, a finger that slides
 * scrolls what is there (or, on an enlarged picture, moves the picture), and two fingers enlarge it. `at` tells
 * where in the picture a finger is, and `go` sends what it did.
 */
export function useTouch(
  surface: RefObject<HTMLElement | null>,
  on: boolean,
  hand: Hand,
  at: (e: { clientX: number; clientY: number }) => LivePoint,
  go: (input: LiveInput, buttons?: number) => void,
  whole: boolean,
) {
  const now = useRef({ hand, at, go, whole });
  now.current = { hand, at, go, whole };
  useEffect(() => {
    const el = surface.current;
    if (!on || !el) return;
    let first: Touch | null = null;
    let last: Touch | null = null;
    let pinch: Pinch | null = null;
    let moved = false;
    let dragging = false;
    let long: ReturnType<typeof setTimeout> | undefined;

    const press = (
      type: "down" | "up",
      where: LivePoint,
      button: "left" | "right" = "left",
      count = 1,
    ) =>
      now.current.go(
        { type, button, count, mods: [], ...where },
        type === "down" ? (button === "left" ? 1 : 2) : 0,
      );
    const click = (
      where: LivePoint,
      button: "left" | "right" = "left",
      times = 1,
    ) => {
      now.current.hand.spot.current = where;
      now.current.hand.setAct("tap");
      for (let n = 1; n <= times; n++) {
        press("down", where, button, n);
        press("up", where, button, n);
      }
    };
    const forget = () => {
      clearTimeout(long);
      if (dragging && last) press("up", now.current.at(last));
      first = null;
      last = null;
      dragging = false;
    };

    const start = (e: TouchEvent) => {
      const [a, b] = [e.touches[0], e.touches[1]];
      if (a && b) {
        forget();
        e.preventDefault();
        pinch = { apart: span(a, b), zoom: now.current.hand.zoom };
        return;
      }
      if (!a || pinch) return;
      first = a;
      last = a;
      moved = false;
      clearTimeout(long);
      if (now.current.hand.act === "drag") return;
      long = setTimeout(() => {
        if (first) click(now.current.at(first), "right");
        first = null;
      }, LONG_MS);
    };

    const move = (e: TouchEvent) => {
      const [a, b] = [e.touches[0], e.touches[1]];
      if (pinch) {
        e.preventDefault();
        if (!a || !b || pinch.apart === 0) return;
        const to = (pinch.zoom * span(a, b)) / pinch.apart;
        now.current.hand.setZoom(Math.min(ZOOM_MAX, Math.max(1, to)));
        return;
      }
      if (!a || !first || !last) return;
      if (
        !moved &&
        Math.hypot(a.clientX - first.clientX, a.clientY - first.clientY) <
          SLIP_PX
      )
        return;
      clearTimeout(long);
      const { hand: h, at: where, go: send, whole: screen } = now.current;
      const started = !moved;
      moved = true;
      if (h.act === "drag") {
        e.preventDefault();
        if (started) {
          dragging = true;
          press("down", where(first));
        }
        send({ type: "move", buttons: 1, ...where(a) }, 1);
      } else if (h.zoom === 1) {
        e.preventDefault();
        const from = where(last);
        const to = where(a);
        const point = where(first);
        h.spot.current = point;
        send({
          type: "wheel",
          ...point,
          dx: from.x - to.x,
          dy: from.y - to.y,
          ...(screen ? { fine: true, mods: [] } : {}),
        });
      }
      last = a;
    };

    const end = (e: TouchEvent) => {
      if (pinch) {
        e.preventDefault();
        if (e.touches.length === 0) pinch = null;
        return;
      }
      clearTimeout(long);
      // the browser would tell the same tap again as a mouse, and open the keyboard for it
      if (!moved || dragging) e.preventDefault();
      if (dragging) now.current.hand.setAct("tap");
      else if (first && !moved) {
        const { act } = now.current.hand;
        const where = now.current.at(first);
        if (act === "drag") click(where);
        else
          click(
            where,
            act === "right" ? "right" : "left",
            act === "double" ? 2 : 1,
          );
      }
      forget();
    };
    const cancel = () => {
      pinch = null;
      forget();
    };

    const opts = { passive: false };
    el.addEventListener("touchstart", start, opts);
    el.addEventListener("touchmove", move, opts);
    el.addEventListener("touchend", end, opts);
    el.addEventListener("touchcancel", cancel);
    return () => {
      cancel();
      el.removeEventListener("touchstart", start);
      el.removeEventListener("touchmove", move);
      el.removeEventListener("touchend", end);
      el.removeEventListener("touchcancel", cancel);
    };
  }, [surface, on]);
}

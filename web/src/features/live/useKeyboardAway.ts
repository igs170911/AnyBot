import { useEffect, useRef } from "react";

/** The window grew by this much: the phone's keyboard is gone, not a bar of the browser. */
const GONE_PX = 120;

/**
 * Android's back button puts the keyboard away and leaves the field as it was: while `open`, `away` is told when the
 * part of the page that is seen grows back.
 */
export function useKeyboardAway(open: boolean, away: () => void) {
  const now = useRef(away);
  now.current = away;
  useEffect(() => {
    const seen = window.visualViewport;
    if (!open || !seen) return;
    let least = seen.height * seen.scale;
    const look = () => {
      const height = seen.height * seen.scale;
      least = Math.min(least, height);
      if (height - least > GONE_PX) now.current();
    };
    seen.addEventListener("resize", look);
    return () => seen.removeEventListener("resize", look);
  }, [open]);
}

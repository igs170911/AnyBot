import { useEffect, useState } from "react";

/** Whether a CSS media query matches now, and follows it as the window changes. */
export function useMedia(query: string): boolean {
  const [on, setOn] = useState(() => window.matchMedia(query).matches);
  useEffect(() => {
    const m = window.matchMedia(query);
    const sync = () => setOn(m.matches);
    sync();
    m.addEventListener("change", sync);
    return () => m.removeEventListener("change", sync);
  }, [query]);
  return on;
}

/** The phone layout: the title switcher becomes a bottom sheet. */
export const PHONE = "(max-width: 720px)";

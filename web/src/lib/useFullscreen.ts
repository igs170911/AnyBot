import { type RefObject, useCallback, useEffect, useState } from "react";

/** Chromium gives a page in full screen every key (Esc, Alt+Tab, Ctrl+W), only over https. */
type Keyboard = { lock?: () => Promise<void> };

/** Whether this window gives the page the keys the system keeps for itself while it is in full screen. */
export function ownsAllKeys(): boolean {
  return (
    document.fullscreenElement !== null &&
    window.isSecureContext &&
    keyboard()?.lock !== undefined
  );
}

function keyboard(): Keyboard | undefined {
  return (navigator as Navigator & { keyboard?: Keyboard }).keyboard;
}

/** The element of `ref` over the whole screen; `can` is false where a browser has no such thing (an iPhone). */
export function useFullscreen(ref: RefObject<HTMLElement | null>) {
  const [on, setOn] = useState(false);
  useEffect(() => {
    const look = () =>
      setOn(ref.current !== null && document.fullscreenElement === ref.current);
    document.addEventListener("fullscreenchange", look);
    return () => document.removeEventListener("fullscreenchange", look);
  }, [ref]);
  const enter = useCallback(async () => {
    try {
      await ref.current?.requestFullscreen();
      if (ownsAllKeys()) await keyboard()?.lock?.();
    } catch {
      // the browser said no: the picture stays where it is
    }
  }, [ref]);
  const leave = useCallback(() => {
    if (document.fullscreenElement) void document.exitFullscreen();
  }, []);
  return { on, can: document.fullscreenEnabled === true, enter, leave };
}

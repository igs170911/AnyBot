/** While the newest text is followed, the chat stays at its end. */
import { type RefObject, useEffect, useLayoutEffect } from "react";

/**
 * Only the chat's own box scrolls: `scrollIntoView` also moves the whole page
 * on a phone with its keyboard open, at every key.
 */
export function useStayAtEnd(
  scroller: RefObject<HTMLDivElement | null>,
  following: RefObject<boolean>,
) {
  // at every draw: any of them may have made the chat longer
  useLayoutEffect(() => {
    const box = scroller.current;
    if (box && following.current) box.scrollTop = box.scrollHeight;
  });
  // the keyboard opened or the input box grew: less room, same newest line
  useEffect(() => {
    const box = scroller.current;
    if (!box) return;
    const watch = new ResizeObserver(() => {
      if (following.current) box.scrollTop = box.scrollHeight;
    });
    watch.observe(box);
    return () => watch.disconnect();
  }, [scroller, following]);
}

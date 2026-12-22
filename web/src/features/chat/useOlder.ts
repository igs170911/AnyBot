/** Reading back in a conversation: older pages load when its top comes into view, or until a searched message is there. */
import { type RefObject, useEffect, useLayoutEffect, useRef } from "react";
import { itemFor } from "./chatState";
import type { useChat } from "./useChat";

/** How long the jumped-to message stays marked. */
const MARK_MS = 2500;

/** Returns the ref of the line above the oldest message. */
export function useOlder({
  chat,
  seq,
  scroller,
  following,
}: {
  chat: ReturnType<typeof useChat>;
  /** The message of a search result to go to. */
  seq?: number;
  scroller: RefObject<HTMLDivElement | null>;
  following: RefObject<boolean>;
}): RefObject<HTMLDivElement | null> {
  const { ready, loadOlder, olderError } = chat;
  const { items, inherited, nextBefore } = chat.state;
  const first = items[0]?.seq ?? 0;
  const top = useRef<HTMLDivElement>(null);
  const anchor = useRef<{ height: number; top: number } | null>(null);
  const jumped = useRef<number | null>(null);
  // a failed page waits for the person to press retry
  const next = ready && !olderError ? nextBefore : null;

  // Scrolled to the top: load the messages before, and keep looking at the
  // same message (the new ones grow the page above it). A new observer reports
  // at once, so a page too short to fill the window asks for the next one.
  useEffect(() => {
    const el = top.current;
    const box = scroller.current;
    if (!el || !box || next === null) return;
    const watch = new IntersectionObserver(
      (seen) => {
        if (!seen.some((e) => e.isIntersecting)) return;
        anchor.current = { height: box.scrollHeight, top: box.scrollTop };
        loadOlder();
      },
      { root: box },
    );
    watch.observe(el);
    return () => watch.disconnect();
  }, [next, loadOlder, scroller]);
  useLayoutEffect(() => {
    const box = scroller.current;
    const was = anchor.current;
    if (!box || !was || first === 0) return;
    anchor.current = null;
    box.scrollTop = was.top + (box.scrollHeight - was.height);
  }, [first, scroller]);

  // Coming from a search result: load back to the message and scroll to it.
  useEffect(() => {
    if (seq === undefined || !ready || jumped.current === seq) return;
    if (first > seq && nextBefore !== null) {
      if (olderError) {
        following.current = false;
        top.current?.scrollIntoView({ block: "start" });
      } else loadOlder();
      return;
    }
    const target = itemFor(items, seq) ?? itemFor(inherited, seq);
    jumped.current = seq;
    following.current = false;
    const el = target
      ? scroller.current?.querySelector<HTMLElement>(
          `[data-seq="${target.seq}"]`,
        )
      : null;
    if (!el) return;
    el.scrollIntoView({ block: "center" });
    el.classList.add("marked");
    setTimeout(() => el.classList.remove("marked"), MARK_MS);
  }, [
    seq,
    ready,
    first,
    nextBefore,
    olderError,
    items,
    inherited,
    loadOlder,
    scroller,
    following,
  ]);
  return top;
}

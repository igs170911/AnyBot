import { useEffect, useRef, useState } from "react";
import type { Align, Side } from "../../ui/usePlacement";
import { usePlacement } from "../../ui/usePlacement";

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
    // the menu scrolling inside itself must not close it
    const shut = (e: Event) => {
      if (!popRef.current?.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener("scroll", shut, true);
    const away = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) setOpen(false);
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("scroll", shut, true);
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open, popRef]);
  return { open, setOpen, ref, popRef };
}

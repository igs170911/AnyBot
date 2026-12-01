import { type CSSProperties, useEffect, useRef, useState } from "react";

const POP_HEIGHT = 220;

/** Where a menu opened from `el` goes: under it and right-aligned, or above when short of room. */
function place(el: HTMLElement | null): CSSProperties {
  if (!el) return {};
  const r = el.getBoundingClientRect();
  const right = Math.max(window.innerWidth - r.right, 0) + 4;
  if (r.bottom + POP_HEIGHT > window.innerHeight)
    return { bottom: window.innerHeight - r.top, right };
  return { top: r.bottom, right };
}

/** Open/closed state of a small menu; it closes on an outside click or Escape. */
export function usePopover<T extends HTMLElement = HTMLDivElement>() {
  const [open, setOpen] = useState(false);
  const ref = useRef<T>(null);
  const [style, setStyle] = useState<CSSProperties>({});
  useEffect(() => {
    if (!open) return;
    setStyle(place(ref.current));
    const shut = () => setOpen(false);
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
  }, [open]);
  return { open, setOpen, ref, style };
}

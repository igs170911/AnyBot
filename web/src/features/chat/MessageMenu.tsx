import { type LucideIcon, MoreHorizontal, Sparkles } from "lucide-react";
import { Fragment, useEffect, useRef } from "react";
import { t, useT } from "../../i18n";
import { MenuItem as Line, MENU, MenuNote, MenuSep } from "../../ui/Menu";
import { RowButton } from "../../ui/RowButton";
import { usePlacement } from "../../ui/usePlacement";

/** One line of a message's ⋯ menu. */
export type MenuItem = {
  key: string;
  label: string;
  icon: LucideIcon;
  run: () => void;
  /** Lines about the words (copy, quote) come first; lines about the turn after a divider. */
  group?: "text" | "turn";
};

/** How long a finger must stay down for the menu to open. */
const LONG_PRESS_MS = 500;
/** How far a finger may move before it counts as scrolling. */
const MOVE_PX = 10;

/**
 * Lets a touch that stays down open the menu (the phone's version of ⋯).
 * Spread the returned handlers on the message's row.
 */
export function useLongPress(open: () => void) {
  const timer = useRef<number | undefined>(undefined);
  const from = useRef<{ x: number; y: number } | null>(null);
  const cancel = () => {
    window.clearTimeout(timer.current);
    from.current = null;
  };
  // The finger started selecting words (the browser's own handles): not a menu press.
  useEffect(() => {
    document.addEventListener("selectionchange", cancel);
    return () => document.removeEventListener("selectionchange", cancel);
  });
  return {
    onPointerDown: (e: React.PointerEvent) => {
      if (e.pointerType !== "touch") return;
      from.current = { x: e.clientX, y: e.clientY };
      timer.current = window.setTimeout(() => {
        from.current = null;
        if (window.getSelection()?.toString()) return;
        open();
      }, LONG_PRESS_MS);
    },
    onPointerMove: (e: React.PointerEvent) => {
      const f = from.current;
      if (f && Math.hypot(e.clientX - f.x, e.clientY - f.y) > MOVE_PX) cancel();
    },
    onPointerUp: cancel,
    onPointerCancel: cancel,
  };
}

/** The ⋯ button of a message and the menu it opens. */
export function MessageMenu(props: {
  items: MenuItem[];
  /** The grey last line: which model wrote it, how long, how many tokens. */
  info?: string;
  open: boolean;
  setOpen: (open: boolean) => void;
}) {
  useT();
  const { items, info, open, setOpen } = props;
  const box = useRef<HTMLSpanElement>(null);
  const pop = usePlacement<HTMLSpanElement>(open, box, { align: "end" });
  // The late close after the button loses focus must not shut a menu opened since.
  const late = useRef<number | undefined>(undefined);
  useEffect(() => {
    if (open) window.clearTimeout(late.current);
  }, [open]);
  // A press anywhere else closes a menu that a long press opened.
  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", away);
    return () => document.removeEventListener("pointerdown", away);
  }, [open, setOpen]);
  return (
    <span className="msg-menu" ref={box}>
      <RowButton
        className="msg-more"
        aria-label={t("chat.msg.moreOptions")}
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        onBlur={(e) => {
          // focus moving into the menu itself is not leaving it
          if (!box.current?.contains(e.relatedTarget as Node | null))
            late.current = window.setTimeout(() => setOpen(false), 150);
        }}
      >
        <MoreHorizontal size={16} />
      </RowButton>
      {open ? (
        <span className={`msg-pop ${MENU}`} role="menu" ref={pop}>
          {items.map((it, i) => (
            <Fragment key={it.key}>
              {i > 0 &&
              (it.group ?? "text") !== (items[i - 1]?.group ?? "text") ? (
                <MenuSep />
              ) : null}
              <Line
                icon={it.icon}
                label={it.label}
                onSelect={() => {
                  setOpen(false);
                  it.run();
                }}
              />
            </Fragment>
          ))}
          {info ? (
            <>
              <MenuSep />
              <MenuNote icon={Sparkles} className="msg-info">
                {info}
              </MenuNote>
            </>
          ) : null}
        </span>
      ) : null}
    </span>
  );
}

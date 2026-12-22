import { Ellipsis, type LucideIcon } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { useT } from "../i18n";
import { isEscape } from "../lib/ime";
import { IconButton } from "./IconButton";
import { MENU, MenuItem, MenuSep } from "./Menu";
import { usePlacement } from "./usePlacement";

export type RowAction = {
  icon: LucideIcon;
  label: string;
  onSelect: () => void;
  /** Red, and always the last line, after a thin rule. */
  danger?: boolean;
  disabled?: boolean;
};

/**
 * What a row can do: an optional Toggle, at most one icon button for the usual
 * action, and everything else in a 「⋯」 menu (delete last, in red).
 */
export function RowActions({
  toggle,
  primary,
  items = [],
}: {
  toggle?: ReactNode;
  primary?: { icon: LucideIcon; label: string; onClick: () => void };
  items?: RowAction[];
}) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  const pop = usePlacement(open, box, { align: "end" });
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      if (!(e.target instanceof Node && box.current?.contains(e.target)))
        setOpen(false);
    };
    const esc = (e: KeyboardEvent) => isEscape(e) && setOpen(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);
  const normal = items.filter((i) => !i.danger);
  const danger = items.filter((i) => i.danger);
  const line = (i: RowAction) => (
    <MenuItem
      key={i.label}
      icon={i.icon}
      label={i.label}
      danger={i.danger}
      disabled={i.disabled}
      onSelect={() => {
        setOpen(false);
        i.onSelect();
      }}
    />
  );
  return (
    <span className="ui-row-actions" ref={box}>
      {toggle}
      {primary ? (
        <IconButton
          icon={primary.icon}
          label={primary.label}
          onClick={primary.onClick}
        />
      ) : null}
      {items.length > 0 ? (
        <IconButton
          icon={Ellipsis}
          label={t("common.more")}
          aria-haspopup="menu"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        />
      ) : null}
      {open ? (
        <div className={MENU} role="menu" ref={pop}>
          {normal.map(line)}
          {normal.length > 0 && danger.length > 0 ? <MenuSep /> : null}
          {danger.map(line)}
        </div>
      ) : null}
    </span>
  );
}

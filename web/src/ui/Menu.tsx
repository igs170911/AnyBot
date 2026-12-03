import { ChevronRight, type LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import "./menu.css";

/**
 * The class every `role="menu"` popover wears (one look for all menus):
 * put it on the element usePlacement positions.
 */
export const MENU = "ui-menu";

/** One line of a menu: an icon, the words, and maybe a note or an arrow at the end. */
export function MenuItem({
  icon: Icon,
  label,
  onSelect,
  danger = false,
  disabled = false,
  title,
  sub,
  end,
  href,
  className,
}: {
  icon: LucideIcon;
  label: ReactNode;
  onSelect?: () => void;
  /** Red, for 刪除 and the like (put it last, after a MenuSep). */
  danger?: boolean;
  disabled?: boolean;
  title?: string;
  /** This line opens a submenu (移至): an arrow, and whether it is open. */
  sub?: { open: boolean };
  /** Grey words at the right end (a state such as 「已開啟」). */
  end?: ReactNode;
  /** A link instead of a button. */
  href?: string;
  className?: string;
}) {
  const cls = [
    "ui-menu-item",
    danger ? "danger" : "",
    sub?.open ? "open" : "",
    className ?? "",
  ]
    .filter(Boolean)
    .join(" ");
  const body = (
    <>
      <Icon size={16} aria-hidden="true" className="ui-menu-icon" />
      <span className="ui-menu-label">{label}</span>
      {end !== undefined ? <span className="ui-menu-end">{end}</span> : null}
      {sub ? (
        <ChevronRight size={14} aria-hidden="true" className="ui-menu-arrow" />
      ) : null}
    </>
  );
  if (href !== undefined)
    return (
      <a role="menuitem" className={cls} href={href} title={title}>
        {body}
      </a>
    );
  return (
    <button
      type="button"
      role="menuitem"
      className={cls}
      disabled={disabled}
      title={title}
      aria-haspopup={sub ? "menu" : undefined}
      aria-expanded={sub ? sub.open : undefined}
      onClick={onSelect}
    >
      {body}
    </button>
  );
}

/** The thin line between groups of related lines. */
export function MenuSep() {
  return <hr className="ui-menu-sep" />;
}

/** A nested list under the line that opened it (the sections of 移至). */
export function MenuSub({
  label,
  children,
}: {
  label: string;
  children: ReactNode;
}) {
  return (
    <div className="ui-menu-sub" role="menu" aria-label={label}>
      {children}
    </div>
  );
}

/** Grey small words that are not a choice (which model wrote it, why it is off). */
export function MenuNote({
  icon: Icon,
  className,
  children,
}: {
  icon?: LucideIcon;
  className?: string;
  children: ReactNode;
}) {
  return (
    <span className={`ui-menu-note${className ? ` ${className}` : ""}`}>
      {Icon ? <Icon size={12} aria-hidden="true" /> : null}
      {children}
    </span>
  );
}

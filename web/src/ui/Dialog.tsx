import { type ReactNode, useEffect, useId, useRef } from "react";
import { useT } from "../i18n";
import { isEscape } from "../lib/ime";
import { Button } from "./Button";
import { useFocusTrap } from "./useFocusTrap";

/**
 * The one dialog: title, body, then 「取消」 (secondary) and the confirm button
 * (primary, or danger for deleting) at the bottom right; `footer` replaces
 * that button row when the buttons depend on the body (it then brings its own
 * 「取消」). `wide` is for a body with a grid of cards. Esc and 「取消」 call
 * `onClose`; focus stays inside while it is open. Render it where it should be
 * (or in a portal): it covers the window.
 */
export function Dialog({
  title,
  label,
  onClose,
  confirm,
  footer,
  wide,
  className,
  children,
}: {
  title: string;
  /** The accessible name, when it should not be the visible title. */
  label?: string;
  onClose: () => void;
  confirm?: {
    label: string;
    onClick: () => void;
    variant?: "primary" | "danger";
    disabled?: boolean;
  };
  footer?: ReactNode;
  wide?: boolean;
  /** An extra class for the box, for a layout of its own. */
  className?: string;
  children?: ReactNode;
}) {
  const t = useT();
  const box = useRef<HTMLDivElement>(null);
  const id = useId();
  useFocusTrap(box, true);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => isEscape(e) && onClose();
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="overlay">
      <div
        className={["dialog", wide && "wide", className]
          .filter(Boolean)
          .join(" ")}
        role="dialog"
        aria-modal="true"
        aria-label={label}
        aria-labelledby={label ? undefined : id}
        ref={box}
      >
        <h2 id={id}>{title}</h2>
        {children}
        <div className="actions">
          {footer ?? (
            <>
              <Button onClick={onClose}>{t("common.cancel")}</Button>
              {confirm && (
                <Button
                  variant={confirm.variant ?? "primary"}
                  disabled={confirm.disabled}
                  onClick={confirm.onClick}
                >
                  {confirm.label}
                </Button>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  );
}

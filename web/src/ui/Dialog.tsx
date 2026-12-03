import { type ReactNode, useEffect, useId, useRef } from "react";
import { useT } from "../i18n";
import { Button } from "./Button";
import { useFocusTrap } from "./useFocusTrap";

/**
 * The one dialog: title, body, then 「取消」 (secondary) and the confirm button
 * (primary, or danger for deleting) at the bottom right. Esc and 「取消」 call
 * `onClose`; focus stays inside while it is open. Render it where it should be
 * (or in a portal): it covers the window.
 */
export function Dialog({
  title,
  label,
  onClose,
  confirm,
  children,
}: {
  title: string;
  /** The accessible name, when it should not be the visible title. */
  label?: string;
  onClose: () => void;
  confirm: {
    label: string;
    onClick: () => void;
    variant?: "primary" | "danger";
    disabled?: boolean;
  };
  children?: ReactNode;
}) {
  const t = useT();
  const box = useRef<HTMLDivElement>(null);
  const id = useId();
  useFocusTrap(box, true);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="overlay">
      <div
        className="dialog"
        role="dialog"
        aria-modal="true"
        aria-label={label}
        aria-labelledby={label ? undefined : id}
        ref={box}
      >
        <h2 id={id}>{title}</h2>
        {children}
        <div className="actions">
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button
            variant={confirm.variant ?? "primary"}
            disabled={confirm.disabled}
            onClick={confirm.onClick}
          >
            {confirm.label}
          </Button>
        </div>
      </div>
    </div>
  );
}

import { X } from "lucide-react";
import { type ReactNode, useEffect, useId } from "react";
import { useT } from "../i18n";
import { IconButton } from "./IconButton";
import "./drawer.css";

/**
 * A panel at the right edge that stays beside the page (no dark cover): a title with a close
 * button, the body, and an optional foot for the one or two actions. Esc closes it unless a
 * dialog or list is open above it. On a phone it takes the whole width.
 */
export function Drawer({
  title,
  onClose,
  children,
  foot,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  foot?: ReactNode;
}) {
  const t = useT();
  const id = useId();
  useEffect(() => {
    const esc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (document.querySelector(".overlay, [role=listbox], [role=menu]"))
        return;
      onClose();
    };
    document.addEventListener("keydown", esc);
    return () => document.removeEventListener("keydown", esc);
  }, [onClose]);
  return (
    <aside className="ui-drawer" aria-labelledby={id}>
      <header className="ui-drawer-head">
        <b id={id}>{title}</b>
        <IconButton icon={X} label={t("common.close")} onClick={onClose} />
      </header>
      <div className="ui-drawer-body">{children}</div>
      {foot ? <footer className="ui-drawer-foot">{foot}</footer> : null}
    </aside>
  );
}

import { Maximize2, Minimize2, X } from "lucide-react";
import { type ReactNode, useEffect, useId, useState } from "react";
import { useT } from "../i18n";
import { isEscape } from "../lib/ime";
import { IconButton } from "./IconButton";
import { Splitter, useSideSplit } from "./Splitter";
import { useMedia } from "./useMedia";
import "./drawer.css";

/** A drawer this narrow puts its buttons closer together. */
const NARROW_PX = 480;

/**
 * A panel at the right edge that stays beside the page (no dark cover): a title with a close
 * button, the body, and an optional foot for the one or two actions. Esc closes it unless a
 * dialog or list is open above it. On a phone it takes the whole width. `size="wide"` is for
 * pictures (a screen, a page): about 60% of the window, and a button in the title bar makes it
 * cover the whole window and back. `tools` sit in the title bar before the buttons; however narrow it
 * gets, the title gives way and the buttons stay in sight. On a computer
 * a line at its left edge drags it wider or narrower (kept per device: one width for every drawer,
 * one for the wide ones).
 */
export function Drawer({
  title,
  onClose,
  children,
  foot,
  size,
  tools,
  lead,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  foot?: ReactNode;
  size?: "wide";
  tools?: ReactNode;
  /** Stands where the title is seen (a list that says what is shown); the title is still its name. */
  lead?: ReactNode;
}) {
  const t = useT();
  const [full, setFull] = useState(false);
  const id = useId();
  const split = useSideSplit(size === "wide" ? "wide" : "drawer");
  const small = useMedia(`(max-width: ${NARROW_PX}px)`);
  const narrow = small || (!full && split !== null && split.value < NARROW_PX);
  useEffect(() => {
    const esc = (e: KeyboardEvent) => {
      if (!isEscape(e)) return;
      if (document.querySelector(".overlay, [role=listbox], [role=menu]"))
        return;
      onClose();
    };
    document.addEventListener("keydown", esc);
    return () => document.removeEventListener("keydown", esc);
  }, [onClose]);
  // a wide drawer that does not cover the window makes the page move aside (drawer.css)
  const beside = size === "wide" && !full;
  useEffect(() => {
    if (!beside) return;
    const root = document.documentElement;
    root.dataset.sideWide = "true";
    return () => {
      delete root.dataset.sideWide;
    };
  }, [beside]);
  return (
    <aside
      className="ui-drawer"
      data-size={size}
      data-full={full || undefined}
      data-narrow={narrow || undefined}
      aria-labelledby={id}
    >
      <header className="ui-drawer-head">
        <b id={id} className={lead ? "sr-only" : undefined}>
          {title}
        </b>
        {lead ? <div className="ui-drawer-lead">{lead}</div> : null}
        <span className="ui-drawer-tools">
          {tools}
          {size === "wide" ? (
            <IconButton
              className="ui-drawer-bigger"
              icon={full ? Minimize2 : Maximize2}
              label={t(full ? "ui.drawer.smaller" : "ui.drawer.bigger")}
              onClick={() => setFull(!full)}
            />
          ) : null}
          <IconButton icon={X} label={t("common.close")} onClick={onClose} />
        </span>
      </header>
      <div className="ui-drawer-body">{children}</div>
      {foot ? <footer className="ui-drawer-foot">{foot}</footer> : null}
      {split && !full ? <Splitter {...split} /> : null}
    </aside>
  );
}

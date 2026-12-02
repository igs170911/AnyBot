import { AppWindow, Bell, LogOut } from "lucide-react";
import { useState } from "react";
import { createPortal } from "react-dom";
import { api } from "../../lib/api";
import { stateLabel } from "../../lib/notifyCore";
import { NotifyDialog } from "../notify/NotifyDialog";
import { useNotify } from "../notify/useNotify";
import type { Install } from "../pwa/InstallCard";
import { usePopover } from "./usePopover";

/** The "你" menu at the bottom of the rail: 「通知」, 「安裝成 App」, log out. */
export function YouMenu({
  install,
  loggedOut,
}: {
  install: Install;
  loggedOut: () => void;
}) {
  const pop = usePopover();
  const notify = useNotify();
  const [notifying, setNotifying] = useState(false);
  return (
    <div ref={pop.ref} className="you-menu">
      <button
        type="button"
        className="me"
        aria-haspopup="menu"
        aria-expanded={pop.open}
        onClick={() => pop.setOpen(!pop.open)}
      >
        <i className="me-dot" aria-hidden="true">
          你
        </i>
        你
      </button>
      {pop.open ? (
        <div
          className="rail-pop you-pop"
          style={{ ...pop.style, right: "auto" }}
          role="menu"
        >
          <button
            type="button"
            role="menuitem"
            className="you-notify"
            onClick={() => {
              pop.setOpen(false);
              setNotifying(true);
            }}
          >
            <Bell size={15} aria-hidden="true" />
            通知
            <span className="you-state">{stateLabel(notify.state)}</span>
          </button>
          {install.showMenu ? (
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                pop.setOpen(false);
                void install.start();
              }}
            >
              <AppWindow size={15} aria-hidden="true" />
              安裝成 App
            </button>
          ) : null}
          {install.showMenu ? <hr /> : null}
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              pop.setOpen(false);
              api.logout().then(loggedOut, loggedOut);
            }}
          >
            <LogOut size={15} aria-hidden="true" />
            登出這台裝置
          </button>
        </div>
      ) : null}
      {notifying
        ? createPortal(
            <NotifyDialog notify={notify} close={() => setNotifying(false)} />,
            document.body,
          )
        : null}
    </div>
  );
}

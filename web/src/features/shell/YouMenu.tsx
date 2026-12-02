import { AppWindow, Bell, LogOut } from "lucide-react";
import { useState } from "react";
import { createPortal } from "react-dom";
import { useT } from "../../i18n";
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
  const t = useT();
  const pop = usePopover({ align: "start" });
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
          {t("shell.you.name")}
        </i>
        {t("shell.you.name")}
      </button>
      {pop.open ? (
        <div className="rail-pop you-pop" ref={pop.popRef} role="menu">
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
            {t("shell.you.notify")}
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
              {t("shell.you.install")}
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
            {t("shell.you.logout")}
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

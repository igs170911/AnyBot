import { AppWindow, LogOut } from "lucide-react";
import { api } from "../../lib/api";
import type { Install } from "../pwa/InstallCard";
import { usePopover } from "./usePopover";

/** The "你" menu at the bottom of the rail. #248 adds 「通知」 above 「安裝成 App」. */
export function YouMenu({
  install,
  loggedOut,
}: {
  install: Install;
  loggedOut: () => void;
}) {
  const pop = usePopover();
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
    </div>
  );
}

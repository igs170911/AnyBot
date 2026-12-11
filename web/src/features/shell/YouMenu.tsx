import { AppWindow, Bell, LogOut } from "lucide-react";
import { useState } from "react";
import { createPortal } from "react-dom";
import { useT } from "../../i18n";
import { api } from "../../lib/api";
import { stateLabel } from "../../lib/notifyCore";
import { useNotify } from "../../lib/useNotify";
import { MENU, MenuItem, MenuSep } from "../../ui/Menu";
import { NotifyDialog } from "../../ui/NotifyDialog";
import { RowButton } from "../../ui/RowButton";
import { usePopover } from "../../ui/usePopover";
import type { Install } from "./InstallCard";
import { useCompactRail } from "./railCompact";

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
  const compact = useCompactRail();
  const notify = useNotify();
  const [notifying, setNotifying] = useState(false);
  return (
    <div ref={pop.ref} className="you-menu">
      <RowButton
        className="me"
        aria-haspopup="menu"
        title={compact ? t("shell.you.name") : undefined}
        aria-expanded={pop.open}
        onClick={() => pop.setOpen(!pop.open)}
      >
        <i className="me-dot" aria-hidden="true">
          {t("shell.you.name")}
        </i>
        <span className="rail-label">{t("shell.you.name")}</span>
      </RowButton>
      {pop.open ? (
        <div className={`${MENU} you-pop`} ref={pop.popRef} role="menu">
          <MenuItem
            icon={Bell}
            label={t("shell.you.notify")}
            end={stateLabel(notify.state)}
            onSelect={() => {
              pop.setOpen(false);
              setNotifying(true);
            }}
          />
          {install.showMenu ? (
            <MenuItem
              icon={AppWindow}
              label={t("shell.you.install")}
              onSelect={() => {
                pop.setOpen(false);
                void install.start();
              }}
            />
          ) : null}
          <MenuSep />
          <MenuItem
            icon={LogOut}
            label={t("shell.you.logout")}
            onSelect={() => {
              pop.setOpen(false);
              api.logout().then(loggedOut, loggedOut);
            }}
          />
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

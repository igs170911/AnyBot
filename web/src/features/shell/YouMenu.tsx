import { AppWindow, Bell, LogOut, Pencil, User } from "lucide-react";
import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { useT } from "../../i18n";
import { api } from "../../lib/api";
import { isEnter } from "../../lib/ime";
import { stateLabel } from "../../lib/notifyCore";
import { useNotify } from "../../lib/useNotify";
import { Dialog } from "../../ui/Dialog";
import { MENU, MenuItem, MenuSep } from "../../ui/Menu";
import { NotifyDialog } from "../../ui/NotifyDialog";
import { RowButton } from "../../ui/RowButton";
import { TextField } from "../../ui/TextField";
import { usePopover } from "../../ui/usePopover";
import type { Install } from "./InstallCard";
import { useCompactRail } from "./railCompact";

const USER_NAME_KEY = "anybot.user.name";

function readUserName(): string {
  try {
    return window.localStorage.getItem(USER_NAME_KEY)?.trim() ?? "";
  } catch {
    return "";
  }
}

/** The account menu at the bottom of the rail: rename, notifications, install, log out. */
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
  const [customName, setCustomName] = useState(readUserName);
  const [renaming, setRenaming] = useState(false);
  const [draftName, setDraftName] = useState("");

  useEffect(() => {
    const onStorage = (e: StorageEvent) => {
      if (e.key === USER_NAME_KEY) setCustomName(readUserName());
    };
    window.addEventListener("storage", onStorage);
    return () => window.removeEventListener("storage", onStorage);
  }, []);

  const displayName = customName || t("shell.you.name");
  const initial = customName ? Array.from(customName)[0] : "";

  const saveName = () => {
    const next = draftName.trim();
    try {
      if (next) window.localStorage.setItem(USER_NAME_KEY, next);
      else window.localStorage.removeItem(USER_NAME_KEY);
    } catch {
      // ignore storage errors
    }
    setCustomName(next);
    setRenaming(false);
  };

  return (
    <div ref={pop.ref} className="you-menu">
      <RowButton
        className="me"
        aria-haspopup="menu"
        title={compact ? displayName : undefined}
        aria-expanded={pop.open}
        onClick={() => pop.setOpen(!pop.open)}
      >
        <i className="me-dot" aria-hidden="true">
          {initial ? initial : <User size={14} />}
        </i>
        <span className="rail-label">{displayName}</span>
      </RowButton>
      {pop.open ? (
        <div className={`${MENU} you-pop`} ref={pop.popRef} role="menu">
          <MenuItem
            icon={Pencil}
            label={t("shell.you.rename")}
            onSelect={() => {
              pop.setOpen(false);
              setDraftName(customName);
              setRenaming(true);
            }}
          />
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
      {renaming
        ? createPortal(
            <Dialog
              title={t("shell.you.renameTitle")}
              onClose={() => setRenaming(false)}
              confirm={{ label: t("shell.you.save"), onClick: saveName }}
            >
              <TextField
                value={draftName}
                onChange={(e) => setDraftName(e.target.value)}
                placeholder={t("shell.you.renamePlaceholder")}
                onKeyDown={(e) => {
                  if (isEnter(e)) {
                    e.preventDefault();
                    saveName();
                  }
                }}
                autoFocus
              />
            </Dialog>,
            document.body,
          )
        : null}
    </div>
  );
}

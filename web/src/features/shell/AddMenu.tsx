import { Bot as BotIcon, FolderPlus, Plus, Upload, Users } from "lucide-react";
import { useState } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { IconButton } from "../../ui/IconButton";
import { MENU, MenuItem, MenuSep } from "../../ui/Menu";
import { botPack } from "../../ui/useBotPack";
import { usePopover } from "../../ui/usePopover";
import type { NewGroup } from "./BotMenu";
import { NewDialog, type NewKind } from "./NewDialog";

/** 「＋」 at the top of the rail: a new Bot, group chat or section, or a Bot from a file. */
export function AddMenu({
  newGroup,
  bots,
  changed,
}: {
  newGroup: NewGroup;
  bots: Bot[];
  changed: () => void;
}) {
  const t = useT();
  const pop = usePopover();
  const [making, setMaking] = useState<NewKind | null>(null);
  const pack = botPack(changed);
  return (
    <div ref={pop.ref} className="add-menu">
      <IconButton
        aria-expanded={pop.open}
        onClick={() => pop.setOpen(!pop.open)}
        icon={Plus}
        label={t("shell.add")}
      />
      {pop.open ? (
        <div className={MENU} ref={pop.popRef} role="menu">
          {(
            [
              ["bot", BotIcon, t("shell.addBot")],
              ["group", Users, t("shell.addGroupChat")],
            ] as const
          ).map(([kind, icon, label]) => (
            <MenuItem
              key={kind}
              icon={icon}
              label={label}
              onSelect={() => {
                pop.setOpen(false);
                setMaking(kind);
              }}
            />
          ))}
          <MenuItem
            icon={FolderPlus}
            label={t("shell.addSection")}
            onSelect={() => {
              pop.setOpen(false);
              newGroup(() => {});
            }}
          />
          <MenuSep />
          <MenuItem
            icon={Upload}
            label={t("ui.pack.import")}
            onSelect={() => {
              pop.setOpen(false);
              void pack.importFile();
            }}
          />
        </div>
      ) : null}
      {making ? (
        <NewDialog
          start={making}
          bots={bots}
          close={() => setMaking(null)}
          changed={changed}
        />
      ) : null}
    </div>
  );
}

import {
  Brain,
  CircleStop,
  Copy,
  Download,
  Folder,
  FolderInput,
  FolderPlus,
  FolderX,
  Pin,
  PinOff,
  SquarePen,
  Trash2,
} from "lucide-react";
import { type Ref, useState } from "react";
import { useT } from "../../i18n";
import { api, type Bot, type Group } from "../../lib/api";
import { go } from "../../lib/router";
import { MENU, MenuItem, MenuSep, MenuSub } from "../../ui/Menu";
import { reasonOf, saving, toast } from "../../ui/toastStore";
import { botPack } from "../../ui/useBotPack";

export type NewGroup = (then: (g: Group) => void) => void;

/** The menu of one Bot: pin, move to a section, edit; 刪除 last. */
export function BotMenu({
  bot,
  groups,
  changed,
  newGroup,
  close,
  remove,
  popRef,
}: {
  bot: Bot;
  groups: Group[];
  changed: () => void;
  newGroup: NewGroup;
  close: () => void;
  /** Asks before deleting (the manage page's dialog). */
  remove: () => void;
  popRef: Ref<HTMLDivElement>;
}) {
  const t = useT();
  const [moving, setMoving] = useState(false);
  const pack = botPack(changed);
  const patch = (p: Parameters<typeof api.updateBot>[1]) => {
    close();
    const send = () =>
      void api.updateBot(bot.id, p).then(changed, (e: unknown) => {
        toast.failed(reasonOf(e), send);
      });
    send();
  };
  const isBot = bot.kind === "bot";
  return (
    <div
      className={MENU}
      ref={popRef}
      role="menu"
      aria-label={t("shell.menu.options", { name: bot.name })}
    >
      <MenuItem
        icon={bot.pinned ? PinOff : Pin}
        label={bot.pinned ? t("shell.menu.unpin") : t("shell.menu.pin")}
        onSelect={() => patch({ pinned: !bot.pinned })}
      />
      {groups.length === 0 ? (
        <MenuItem
          icon={FolderPlus}
          label={t("shell.menu.moveNew")}
          onSelect={() => {
            close();
            newGroup((g) => patch({ group_id: g.id }));
          }}
        />
      ) : (
        <MenuItem
          icon={FolderInput}
          label={t("shell.menu.move")}
          sub={{ open: moving }}
          onSelect={() => setMoving(!moving)}
        />
      )}
      {moving && groups.length > 0 ? (
        <MenuSub label={t("shell.menu.moveLabel")}>
          {groups.map((g) => (
            <MenuItem
              key={g.id}
              icon={Folder}
              label={g.name}
              disabled={bot.group_id === g.id}
              onSelect={() => patch({ group_id: g.id })}
            />
          ))}
          <MenuItem
            icon={FolderX}
            label={t("shell.menu.noSection")}
            disabled={bot.group_id === null}
            onSelect={() => patch({ group_id: null })}
          />
          <MenuItem
            icon={FolderPlus}
            label={t("shell.menu.newSection")}
            onSelect={() => {
              close();
              newGroup((g) => patch({ group_id: g.id }));
            }}
          />
        </MenuSub>
      ) : null}
      <MenuSep />
      {isBot ? (
        <>
          <MenuItem
            icon={Brain}
            label={t("shell.menu.memory")}
            onSelect={() => {
              close();
              go(`#/memory/bot/${bot.id}`);
            }}
          />
          <MenuItem
            icon={Copy}
            label={t("ui.pack.copy")}
            onSelect={() => {
              close();
              void pack.copy(bot);
            }}
          />
          <MenuItem
            icon={Download}
            label={t("ui.pack.export")}
            onSelect={() => {
              close();
              void pack.exportFile(bot);
            }}
          />
          <MenuSep />
          <MenuItem
            icon={CircleStop}
            label={t("shell.menu.stop")}
            onSelect={() => {
              close();
              void saving(() => api.stopBot(bot.id), t("shell.menu.stopped"));
            }}
          />
        </>
      ) : null}
      <MenuItem
        icon={SquarePen}
        label={t("shell.menu.editBot")}
        onSelect={() => {
          close();
          go(`#/manage/bot/${bot.id}`);
        }}
      />
      <MenuSep />
      <MenuItem
        icon={Trash2}
        label={t("shell.menu.delete")}
        danger
        onSelect={() => {
          close();
          remove();
        }}
      />
    </div>
  );
}

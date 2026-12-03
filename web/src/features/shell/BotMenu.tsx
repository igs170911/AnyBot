import { type Ref, useState } from "react";
import { useT } from "../../i18n";
import { api, type Bot, type Group } from "../../lib/api";
import { go } from "../../lib/router";
import { saving } from "../../ui/toastStore";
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
    api
      .updateBot(bot.id, p)
      .then(changed)
      .catch(() => {});
  };
  return (
    <div
      className="rail-pop"
      ref={popRef}
      role="menu"
      aria-label={t("shell.menu.options", { name: bot.name })}
    >
      <button
        type="button"
        role="menuitem"
        onClick={() => patch({ pinned: !bot.pinned })}
      >
        {bot.pinned ? t("shell.menu.unpin") : t("shell.menu.pin")}
      </button>
      {groups.length === 0 ? (
        <button
          type="button"
          role="menuitem"
          onClick={() => {
            close();
            newGroup((g) => patch({ group_id: g.id }));
          }}
        >
          {t("shell.menu.moveNew")}
        </button>
      ) : (
        <button
          type="button"
          role="menuitem"
          aria-haspopup="menu"
          aria-expanded={moving}
          onClick={() => setMoving(!moving)}
        >
          {t("shell.menu.move")}
        </button>
      )}
      {moving && groups.length > 0 ? (
        <div
          className="rail-sub"
          role="menu"
          aria-label={t("shell.menu.moveLabel")}
        >
          {groups.map((g) => (
            <button
              key={g.id}
              type="button"
              role="menuitem"
              disabled={bot.group_id === g.id}
              onClick={() => patch({ group_id: g.id })}
            >
              {g.name}
            </button>
          ))}
          <button
            type="button"
            role="menuitem"
            disabled={bot.group_id === null}
            onClick={() => patch({ group_id: null })}
          >
            {t("shell.menu.noSection")}
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              close();
              newGroup((g) => patch({ group_id: g.id }));
            }}
          >
            {t("shell.menu.newSection")}
          </button>
        </div>
      ) : null}
      {bot.kind === "bot" ? (
        <>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              close();
              void pack.copy(bot);
            }}
          >
            {t("ui.pack.copy")}
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              close();
              void pack.exportFile(bot);
            }}
          >
            {t("ui.pack.export")}
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              close();
              void saving(() => api.stopBot(bot.id), t("shell.menu.stopped"));
            }}
          >
            {t("shell.menu.stop")}
          </button>
        </>
      ) : null}
      <button
        type="button"
        role="menuitem"
        onClick={() => {
          close();
          go(`#/manage/bot/${bot.id}`);
        }}
      >
        {t("shell.menu.editBot")}
      </button>
      <hr />
      <button
        type="button"
        role="menuitem"
        className="danger"
        onClick={() => {
          close();
          remove();
        }}
      >
        {t("shell.menu.delete")}
      </button>
    </div>
  );
}

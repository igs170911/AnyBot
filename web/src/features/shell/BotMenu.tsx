import { type CSSProperties, useState } from "react";
import { api, type Bot, type Group } from "../../lib/api";
import { go } from "../../lib/router";

export type NewGroup = (then: (g: Group) => void) => void;

/** The menu of one Bot: pin, move to a section, edit. */
export function BotMenu({
  bot,
  groups,
  changed,
  newGroup,
  close,
  style,
}: {
  bot: Bot;
  groups: Group[];
  changed: () => void;
  newGroup: NewGroup;
  close: () => void;
  style: CSSProperties;
}) {
  const [moving, setMoving] = useState(false);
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
      style={style}
      role="menu"
      aria-label={`${bot.name} 選項`}
    >
      <button
        type="button"
        role="menuitem"
        onClick={() => patch({ pinned: !bot.pinned })}
      >
        {bot.pinned ? "取消釘選" : "釘選"}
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
          移至新分區
        </button>
      ) : (
        <button
          type="button"
          role="menuitem"
          aria-haspopup="menu"
          aria-expanded={moving}
          onClick={() => setMoving(!moving)}
        >
          移至 ›
        </button>
      )}
      {moving && groups.length > 0 ? (
        <div className="rail-sub" role="menu" aria-label="移至">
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
            沒有分區
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              close();
              newGroup((g) => patch({ group_id: g.id }));
            }}
          >
            新增分區…
          </button>
        </div>
      ) : null}
      <button
        type="button"
        role="menuitem"
        onClick={() => {
          close();
          go(`#/manage/bot/${bot.id}`);
        }}
      >
        編輯 Bot
      </button>
    </div>
  );
}

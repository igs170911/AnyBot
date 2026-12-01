import {
  ArrowLeft,
  Ellipsis,
  SlidersHorizontal,
  Trash2,
  Wand2,
} from "lucide-react";
import { useState } from "react";
import { BotFace } from "../../../avatar/BotFace";
import type { BotDetail } from "../../../lib/api";

export function DefaultHeader() {
  return (
    <header className="bot-head">
      <span className="head-icon">
        <SlidersHorizontal size={40} />
      </span>
      <div className="head-text">
        <h1>所有 Bot 的預設</h1>
      </div>
    </header>
  );
}

export function BotHeader({
  bot,
  rename,
  editFace,
  remove,
}: {
  bot: BotDetail;
  rename: (name: string) => void;
  editFace: () => void;
  remove: () => void;
}) {
  const [name, setName] = useState(bot.name);
  const [menu, setMenu] = useState(false);
  const commit = () => {
    const next = name.trim();
    if (next === "" || next === bot.name) setName(bot.name);
    else rename(next);
  };
  return (
    <header className="bot-head">
      <BotFace face={bot.face} scale={5} title={bot.name} />
      <div className="head-text">
        <input
          className="name-input"
          aria-label="名字"
          value={name}
          maxLength={60}
          onChange={(e) => setName(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
        />
        <button type="button" className="link-btn" onClick={editFace}>
          <Wand2 size={15} />
          捏臉
        </button>
      </div>
      <div className="menu-wrap">
        <button
          type="button"
          className="icon-btn"
          aria-label="更多"
          aria-expanded={menu}
          onClick={() => setMenu(!menu)}
        >
          <Ellipsis size={20} />
        </button>
        {menu && (
          <div className="menu" role="menu">
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                setMenu(false);
                remove();
              }}
            >
              <Trash2 size={15} />
              刪除
            </button>
          </div>
        )}
      </div>
    </header>
  );
}

export function BackLink() {
  return (
    <a href="#/manage/bot" className="back-link">
      <ArrowLeft size={15} />
      Bot
    </a>
  );
}

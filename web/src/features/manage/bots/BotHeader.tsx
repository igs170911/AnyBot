import {
  ArrowLeft,
  Ellipsis,
  Pin,
  PinOff,
  SlidersHorizontal,
  Trash2,
  Wand2,
} from "lucide-react";
import { useRef, useState } from "react";
import { BotFace } from "../../../avatar/BotFace";
import type { BotDetail } from "../../../lib/api";
import { usePlacement } from "../../../ui/usePlacement";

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
  togglePin,
  remove,
}: {
  bot: BotDetail;
  rename: (name: string) => void;
  editFace: () => void;
  togglePin: () => void;
  remove: () => void;
}) {
  const [name, setName] = useState(bot.name);
  const [menu, setMenu] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const pop = usePlacement(menu, wrap, { align: "end" });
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
      <div className="menu-wrap" ref={wrap}>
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
          <div className="menu" role="menu" ref={pop}>
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                setMenu(false);
                togglePin();
              }}
            >
              {bot.pinned ? <PinOff size={15} /> : <Pin size={15} />}
              {bot.pinned ? "取消釘選" : "釘選到左欄"}
            </button>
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

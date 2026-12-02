import {
  ArrowLeft,
  Copy,
  Download,
  Ellipsis,
  Pin,
  PinOff,
  SlidersHorizontal,
  Trash2,
  Wand2,
} from "lucide-react";
import { useRef, useState } from "react";
import { BotFace } from "../../../avatar/BotFace";
import { t, useT } from "../../../i18n";
import type { BotDetail } from "../../../lib/api";
import { usePlacement } from "../../../ui/usePlacement";

export function DefaultHeader() {
  useT();
  return (
    <header className="bot-head">
      <span className="head-icon">
        <SlidersHorizontal size={40} />
      </span>
      <div className="head-text">
        <h1>{t("bots.defaultAll")}</h1>
      </div>
    </header>
  );
}

export function BotHeader({
  bot,
  rename,
  editFace,
  togglePin,
  copy,
  exportFile,
  remove,
}: {
  bot: BotDetail;
  rename: (name: string) => void;
  editFace: () => void;
  togglePin: () => void;
  copy: () => void;
  exportFile: () => void;
  remove: () => void;
}) {
  useT();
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
          aria-label={t("bots.name")}
          value={name}
          maxLength={40}
          onChange={(e) => setName(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
        />
        <button type="button" className="link-btn" onClick={editFace}>
          <Wand2 size={15} />
          {t("bots.face")}
        </button>
      </div>
      <div className="menu-wrap" ref={wrap}>
        <button
          type="button"
          className="icon-btn"
          aria-label={t("bots.more")}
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
              {bot.pinned ? t("bots.unpin") : t("bots.pin")}
            </button>
            {bot.kind === "bot" ? (
              <>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setMenu(false);
                    copy();
                  }}
                >
                  <Copy size={15} />
                  {t("ui.pack.copy")}
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setMenu(false);
                    exportFile();
                  }}
                >
                  <Download size={15} />
                  {t("ui.pack.export")}
                </button>
              </>
            ) : null}
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                setMenu(false);
                remove();
              }}
            >
              <Trash2 size={15} />
              {t("bots.delete")}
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

import {
  Copy,
  Download,
  MessageSquare,
  Pin,
  PinOff,
  SlidersHorizontal,
  Trash2,
  Wand2,
} from "lucide-react";
import { BotFace } from "../../../avatar/BotFace";
import { t, useT } from "../../../i18n";
import type { BotDetail } from "../../../lib/api";
import { isEnter } from "../../../lib/ime";
import { go } from "../../../lib/router";
import { Button } from "../../../ui/Button";
import { type RowAction, RowActions } from "../../../ui/RowActions";
import { RowButton } from "../../../ui/RowButton";
import { TextField } from "../../../ui/TextField";
import { useEditable } from "../../../ui/useEditable";

/** Same limit the server enforces (`DESCRIPTION_MAX`). */
export const DESCRIPTION_MAX = 200;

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
  setDescription,
  editFace,
  togglePin,
  copy,
  exportFile,
  remove,
}: {
  bot: BotDetail;
  rename: (name: string) => void;
  setDescription: (description: string) => void;
  editFace: () => void;
  togglePin: () => void;
  copy: () => void;
  exportFile: () => void;
  remove: () => void;
}) {
  useT();
  const name = useEditable(bot.name);
  const commit = () => {
    const next = name.text.trim();
    if (next === "" || next === bot.name) name.type(bot.name);
    else {
      name.sent(next);
      rename(next);
    }
  };
  const desc = useEditable(bot.description);
  const commitDesc = () => {
    const next = desc.text.trim();
    if (next === bot.description) desc.type(next);
    else {
      desc.sent(next);
      setDescription(next);
    }
  };
  const items: RowAction[] = [
    {
      icon: bot.pinned ? PinOff : Pin,
      label: bot.pinned ? t("bots.unpin") : t("bots.pin"),
      onSelect: togglePin,
    },
    ...(bot.kind === "bot"
      ? [
          { icon: Copy, label: t("ui.pack.copy"), onSelect: copy },
          { icon: Download, label: t("ui.pack.export"), onSelect: exportFile },
        ]
      : []),
    { icon: Trash2, label: t("bots.delete"), onSelect: remove, danger: true },
  ];
  return (
    <header className="bot-head">
      <RowButton
        className="head-face"
        aria-label={t("bots.face")}
        title={t("bots.face")}
        onClick={editFace}
      >
        <BotFace face={bot.face} scale={4} title={bot.name} />
        <Wand2 size={16} aria-hidden="true" />
      </RowButton>
      <div className="head-text">
        <TextField
          aria-label={t("bots.name")}
          value={name.text}
          maxLength={60}
          onChange={(e) => name.type(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => isEnter(e) && e.currentTarget.blur()}
        />
        <TextField
          aria-label={t("bots.description")}
          placeholder={t("bots.descriptionHint")}
          value={desc.text}
          maxLength={DESCRIPTION_MAX}
          onChange={(e) => desc.type(e.target.value)}
          onBlur={commitDesc}
          onKeyDown={(e) => isEnter(e) && e.currentTarget.blur()}
        />
      </div>
      <Button
        size="sm"
        aria-label={t("bots.chatWith")}
        onClick={() => go(`#/chat/${bot.id}`)}
      >
        <MessageSquare size={16} />
        <span className="head-word">{t("bots.chatWith")}</span>
      </Button>
      <RowActions items={items} />
    </header>
  );
}

import { ChevronDown } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { PHONE, useMedia } from "../../ui/useMedia";
import { usePlacement } from "../../ui/usePlacement";
import { SwitcherPanel } from "./SwitcherPanel";
import { startThread } from "./useThreadActions";
import "./threads.css";

/**
 * The chat header's title: 「Bot 名稱 ／ 對話名稱 ▾」. It opens the Bot's
 * conversation list as a popover (a bottom sheet on a phone). ⌘N / Ctrl+N
 * starts a new conversation from anywhere in the chat.
 */
export function ThreadSwitcher({
  bot,
  threadId,
  title,
  onBot,
}: {
  bot: Bot;
  threadId?: number;
  title: string;
  /** Clicking the Bot's face and name (opens its settings). */
  onBot?: () => void;
}) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const phone = useMedia(PHONE);
  const button = useRef<HTMLButtonElement>(null);
  const pop = usePlacement(open && !phone, button, {
    align: "start",
    scroll: false,
  });
  const close = () => setOpen(false);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() === "n" && (e.metaKey || e.ctrlKey)) {
        if (e.shiftKey || e.altKey) return;
        e.preventDefault();
        setOpen(false);
        void startThread(bot.id).catch(() => {});
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [bot.id]);

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      const at = e.target as Node;
      if (button.current?.contains(at)) return;
      if (document.querySelector(".ts-pop, .ts-sheet")?.contains(at)) return;
      setOpen(false);
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      // the ⋯ menu of a row or the delete dialog takes the key first
      if (document.querySelector(".thread-pop, .overlay")) return;
      setOpen(false);
      button.current?.focus();
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);

  const panel = <SwitcherPanel bot={bot} current={threadId} close={close} />;
  return (
    <>
      <div className="ts">
        {onBot ? (
          <button
            type="button"
            className="ts-bot-btn"
            aria-label={t("threads.sw.bot", { name: bot.name })}
            onClick={onBot}
          >
            <BotFace face={bot.face} scale={1.5} />
            <b className="ts-bot">{bot.name}</b>
          </button>
        ) : (
          <span className="ts-bot-btn">
            <BotFace face={bot.face} scale={1.5} />
            <b className="ts-bot">{bot.name}</b>
          </span>
        )}
        <span className="ts-slash" aria-hidden="true" />
        <button
          type="button"
          ref={button}
          className="ts-btn"
          aria-haspopup="dialog"
          aria-expanded={open}
          aria-label={t("threads.sw.button", { name: bot.name, title })}
          onClick={() => setOpen(!open)}
        >
          <span className="title">{title}</span>
          <ChevronDown size={15} aria-hidden="true" />
        </button>
      </div>
      {open && !phone ? (
        <div
          className="ts-pop"
          role="dialog"
          aria-label={t("threads.sw.label")}
          ref={pop}
        >
          {panel}
        </div>
      ) : null}
      {open && phone ? (
        <>
          <button
            type="button"
            className="ts-scrim"
            aria-label={t("threads.sw.close")}
            onClick={close}
          />
          <div
            className="ts-sheet"
            role="dialog"
            aria-label={t("threads.sw.label")}
          >
            {panel}
          </div>
        </>
      ) : null}
    </>
  );
}

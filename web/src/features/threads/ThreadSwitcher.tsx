import { useEffect, useRef, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { isEscape } from "../../lib/ime";
import { newThread } from "../../lib/newThread";
import { setBaseTitle } from "../../lib/tabAlert";
import { PHONE, useMedia } from "../../ui/useMedia";
import { usePlacement } from "../../ui/usePlacement";
import { SwitcherPanel } from "./SwitcherPanel";
import "./threads.css";
import { BotPill } from "../../ui/BotPill";
import { RowButton } from "../../ui/RowButton";
import { reasonOf, toast } from "../../ui/toastStore";

/**
 * The chat header's capsule (Bot face, name, chevron). It opens the Bot's
 * conversation list as a popover (a bottom sheet on a phone). ⌘N / Ctrl+N
 * starts a new conversation from anywhere in the chat.
 */
export function ThreadSwitcher({
  bot,
  threadId,
  title,
}: {
  bot: Bot;
  threadId?: number;
  title: string;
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

  // the tab says which conversation this is: 「對話標題 · Bot 名字」
  useEffect(() => {
    setBaseTitle(`${title} · ${bot.name}`);
    return () => setBaseTitle(null);
  }, [title, bot.name]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() === "n" && (e.metaKey || e.ctrlKey)) {
        if (e.shiftKey || e.altKey) return;
        e.preventDefault();
        setOpen(false);
        void newThread(bot.id, threadId).catch((e) =>
          toast.problem(reasonOf(e)),
        );
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [bot.id, threadId]);

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      const at = e.target as Node;
      if (button.current?.contains(at)) return;
      // 復原 in the line at the bottom: the row is to be seen coming back
      if (at instanceof Element && at.closest(".ts-pop, .ts-sheet, .toasts"))
        return;
      setOpen(false);
    };
    const esc = (e: KeyboardEvent) => {
      if (!isEscape(e)) return;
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
  const subtitle =
    threadId !== undefined && title && title !== t("chat.msg.newChat")
      ? title
      : undefined;
  return (
    <>
      <BotPill
        className="ts-btn"
        ref={button}
        face={<BotFace face={bot.face} scale={1.5} />}
        name={bot.name}
        subtitle={subtitle}
        open={open}
        aria-haspopup="dialog"
        aria-label={t("threads.sw.button", { name: bot.name, title })}
        onClick={() => setOpen(!open)}
      />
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
          <RowButton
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

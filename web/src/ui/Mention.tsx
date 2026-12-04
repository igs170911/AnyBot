import type { ReactNode } from "react";
import {
  type MentionBot,
  splitMentions,
  useMentionBots,
} from "../lib/mentions";
import { go } from "../lib/router";
import "./mention.css";

/** 「@名字」 as a coloured tag; pressing it opens that Bot's chat. A deleted Bot is grey and does nothing. */
export function Mention({
  bot,
  thread,
  seq,
  children,
}: {
  bot: MentionBot;
  /** Open this conversation of the Bot instead of its latest one. */
  thread?: number;
  /** Scroll that conversation to this message (needs `thread`). */
  seq?: number;
  children: ReactNode;
}) {
  if (bot.gone) return <span className="mention gone">{children}</span>;
  const href = `#/chat/${bot.id}${thread ? `/${thread}${seq ? `/${seq}` : ""}` : ""}`;
  return (
    <a
      className="mention"
      href={href}
      onClick={(e) => {
        e.preventDefault();
        go(href);
      }}
    >
      {children}
    </a>
  );
}

/** Plain text in which 「@名字」 of known Bots are tags. */
export function MentionText({ text }: { text: string }) {
  const bots = useMentionBots();
  let at = 0;
  return (
    <>
      {splitMentions(text, bots).map((p) => {
        const key = at;
        at += typeof p === "string" ? p.length : p.text.length;
        return typeof p === "string" ? (
          <span key={key}>{p}</span>
        ) : (
          <Mention key={key} bot={p.bot}>
            {p.text}
          </Mention>
        );
      })}
    </>
  );
}

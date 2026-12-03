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
  children,
}: {
  bot: MentionBot;
  children: ReactNode;
}) {
  if (bot.gone) return <span className="mention gone">{children}</span>;
  return (
    <a
      className="mention"
      href={`#/chat/${bot.id}`}
      onClick={(e) => {
        e.preventDefault();
        go(`#/chat/${bot.id}`);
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

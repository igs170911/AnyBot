import { MoreHorizontal } from "lucide-react";
import type { HTMLAttributes, ReactNode } from "react";
import { ChatFace } from "../../avatar/ChatFace";
import { useT } from "../../i18n";
import type { Bot, Group } from "../../lib/api";
import { plainText } from "../../lib/plainText";
import { go } from "../../lib/router";
import { RowButton } from "../../ui/RowButton";
import { deleteBot } from "../../ui/undoDelete";
import { usePopover } from "../../ui/usePopover";
import { BotMenu, type NewGroup } from "./BotMenu";
import { useCompactRail } from "./railCompact";

import type { Answering } from "./useAnswering";

/** Faces in the faces-only list: the picture (with its margin) fits the 40px column of a 64px list. */
const COMPACT_SCALE = 1.4;

/** The yellow dot (waiting for you) or the blue one (unread) at the right of a Bot. */
function BotDot({ bot, current }: { bot: Bot; current?: number }) {
  const t = useT();
  if (bot.waiting)
    return (
      <span
        className="bot-dot wait"
        role="img"
        aria-label={t("shell.dot.waiting")}
      />
    );
  if (bot.unread && bot.id !== current)
    return (
      <span
        className="bot-dot unread"
        role="img"
        aria-label={t("shell.dot.unread")}
      />
    );
  return null;
}

type Shared = {
  /** Every Bot, to find a group chat's members. */
  bots: Bot[];
  /** Who is answering in each group chat. */
  answering: Answering;
  groups: Group[];
  changed: () => void;
  newGroup: NewGroup;
  current?: number;
};

/** The rail's 刪除: it also leaves the chat of a Bot that is gone, and comes back to it. */
function removeBot(bot: Bot, changed: () => void) {
  const from = window.location.hash;
  const open = new RegExp(`^#/chat/${bot.id}(/|$)`).test(from);
  void deleteBot(bot, {
    gone: () => {
      changed();
      if (open) go("#/");
    },
    back: () => {
      changed();
      if (open) go(from);
    },
  });
}

/** One Bot's cell: the link (face + `text`), its "..." menu, and a right click. */
function BotCell({
  bot,
  bots,
  answering,
  groups,
  changed,
  newGroup,
  current,
  scale,
  text,
  title,
  li,
}: Shared & {
  bot: Bot;
  scale: number;
  text: ReactNode;
  title?: string;
  li?: HTMLAttributes<HTMLLIElement>;
}) {
  const t = useT();
  const pop = usePopover<HTMLLIElement>();
  // only faces: the name is the tooltip, and every face is the same size
  const compact = useCompactRail();
  return (
    <li
      ref={pop.ref}
      {...li}
      onContextMenu={(e) => {
        e.preventDefault();
        pop.setOpen(true);
      }}
    >
      <a
        href={`#/chat/${bot.id}`}
        title={compact ? bot.name : title}
        aria-label={bot.name}
        aria-current={bot.id === current ? "page" : undefined}
      >
        <ChatFace
          bot={bot}
          bots={bots}
          scale={compact ? COMPACT_SCALE : scale}
          speaker={answering[bot.id]?.speaker}
          mood={answering[bot.id]?.mood}
        />
        {text}
        <BotDot bot={bot} current={current} />
      </a>
      <RowButton
        className="more-btn"
        aria-label={t("shell.menu.options", { name: bot.name })}
        aria-expanded={pop.open}
        onClick={() => pop.setOpen(!pop.open)}
      >
        <MoreHorizontal size={15} />
      </RowButton>
      {pop.open ? (
        <BotMenu
          bot={bot}
          groups={groups}
          changed={changed}
          newGroup={newGroup}
          close={() => pop.setOpen(false)}
          remove={() => removeBot(bot, changed)}
          popRef={pop.popRef}
        />
      ) : null}
    </li>
  );
}

/** One Bot in a section: face, name, last line; the "..." menu or a right click opens its menu. */
export function BotRow({ bot, ...rest }: Shared & { bot: Bot }) {
  return (
    <BotCell
      bot={bot}
      {...rest}
      scale={1.5}
      li={{
        className: "bot-row",
        draggable: true,
        onDragStart: (e) =>
          e.dataTransfer.setData("text/bot-id", String(bot.id)),
      }}
      text={
        <span className="bot-row-text">
          <span className="name">{bot.name}</span>
          {bot.last_line ? (
            <span className="sub last-line">{plainText(bot.last_line)}</span>
          ) : null}
        </span>
      }
    />
  );
}

/** A cell of the pinned grid. */
export function PinnedCell({ bot, ...rest }: Shared & { bot: Bot }) {
  return (
    <BotCell
      bot={bot}
      {...rest}
      scale={3}
      title={bot.name}
      text={<span className="name">{bot.name}</span>}
    />
  );
}

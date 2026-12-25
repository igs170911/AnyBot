import { MoreHorizontal } from "lucide-react";
import type { HTMLAttributes, ReactNode } from "react";
import { ChatFace } from "../../avatar/ChatFace";
import { useT } from "../../i18n";
import type { Bot, Group } from "../../lib/api";
import { botHref } from "../../lib/botHref";
import { plainText } from "../../lib/plainText";
import { go } from "../../lib/router";
import { RowButton } from "../../ui/RowButton";
import { deleteBot } from "../../ui/undoDelete";
import { usePopover } from "../../ui/usePopover";
import { BotDot } from "./BotDot";
import { BotAt, saysWhy } from "./BotLine";
import { BotMenu, type NewGroup } from "./BotMenu";
import { useCompactRail } from "./railCompact";
import type { Answering } from "./useAnswering";

/** Faces in the faces-only list: the picture (with its margin) fits the 40px column of a 64px list. */
const COMPACT_SCALE = 1.4;

/** A pinned face: the picture with its margin is 36px wide. */
const PINNED_SCALE = 36 / 28;

type Shared = {
  /** Every Bot, to find a group chat's members. */
  bots: Bot[];
  /** Who is answering in each group chat. */
  answering: Answering;
  groups: Group[];
  changed: () => void;
  newGroup: NewGroup;
  current?: number;
  /** The conversation open now. */
  open?: number;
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
  open,
  scale,
  text,
  end,
  title,
  li,
  done,
  dotless = false,
}: Shared & {
  bot: Bot;
  scale: number;
  text: ReactNode;
  /** At the right, in the middle of the row. */
  end?: ReactNode;
  title?: string;
  li?: HTMLAttributes<HTMLLIElement>;
  /** It was opened. */
  done?: () => void;
  /** The words say what the dot would. */
  dotless?: boolean;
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
        href={botHref(bot)}
        onClick={done}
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
        {end}
        {dotless && !compact ? null : <BotDot bot={bot} open={open} />}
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

/** One Bot in a section, on one line: face, name, and at the right what it is at or how long ago (its last words are the tooltip); the "..." menu or a right click opens its menu. */
export function BotRow({
  bot,
  ...rest
}: Shared & { bot: Bot; done?: () => void }) {
  return (
    <BotCell
      bot={bot}
      {...rest}
      scale={1}
      dotless={saysWhy(bot)}
      li={{
        className: "bot-row",
        draggable: true,
        onDragStart: (e) =>
          e.dataTransfer.setData("text/bot-id", String(bot.id)),
      }}
      title={bot.last_line ? plainText(bot.last_line) : undefined}
      text={<span className="name">{bot.name}</span>}
      end={<BotAt bot={bot} />}
    />
  );
}

/** A cell of the pinned grid. */
export function PinnedCell({ bot, ...rest }: Shared & { bot: Bot }) {
  return (
    <BotCell
      bot={bot}
      {...rest}
      scale={PINNED_SCALE}
      title={bot.name}
      text={<span className="name">{bot.name}</span>}
    />
  );
}

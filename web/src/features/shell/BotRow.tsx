import { MoreHorizontal } from "lucide-react";
import { ChatFace } from "../../avatar/ChatFace";
import { useT } from "../../i18n";
import type { Bot, Group } from "../../lib/api";
import { plainText } from "../../lib/plainText";
import { BotMenu, type NewGroup } from "./BotMenu";
import type { Answering } from "./useAnswering";
import { usePopover } from "./usePopover";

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

/** One Bot in a section: face, name, last line; the "..." menu or a right click opens its menu. */
export function BotRow({
  bot,
  bots,
  answering,
  groups,
  changed,
  newGroup,
  current,
}: Shared & { bot: Bot }) {
  const t = useT();
  const pop = usePopover<HTMLLIElement>();
  return (
    <li
      ref={pop.ref}
      className="bot-row"
      draggable
      onDragStart={(e) => e.dataTransfer.setData("text/bot-id", String(bot.id))}
      onContextMenu={(e) => {
        e.preventDefault();
        pop.setOpen(true);
      }}
    >
      <a
        href={`#/chat/${bot.id}`}
        aria-label={bot.name}
        aria-current={bot.id === current ? "page" : undefined}
      >
        <ChatFace
          bot={bot}
          bots={bots}
          scale={1.5}
          speaker={answering[bot.id]?.speaker}
          mood={answering[bot.id]?.mood}
        />
        <span className="bot-row-text">
          <span className="name">{bot.name}</span>
          {bot.last_line ? (
            <span className="sub last-line">{plainText(bot.last_line)}</span>
          ) : null}
        </span>
        <BotDot bot={bot} current={current} />
      </a>
      <button
        type="button"
        className="more-btn"
        aria-label={t("shell.menu.options", { name: bot.name })}
        aria-expanded={pop.open}
        onClick={() => pop.setOpen(!pop.open)}
      >
        <MoreHorizontal size={15} />
      </button>
      {pop.open ? (
        <BotMenu
          bot={bot}
          groups={groups}
          changed={changed}
          newGroup={newGroup}
          close={() => pop.setOpen(false)}
          popRef={pop.popRef}
        />
      ) : null}
    </li>
  );
}

/** A cell of the pinned grid. */
export function PinnedCell({
  bot,
  bots,
  answering,
  groups,
  changed,
  newGroup,
  current,
}: Shared & { bot: Bot }) {
  const t = useT();
  const pop = usePopover<HTMLLIElement>();
  return (
    <li
      ref={pop.ref}
      onContextMenu={(e) => {
        e.preventDefault();
        pop.setOpen(true);
      }}
    >
      <a
        href={`#/chat/${bot.id}`}
        title={bot.name}
        aria-label={bot.name}
        aria-current={bot.id === current ? "page" : undefined}
      >
        <ChatFace
          bot={bot}
          bots={bots}
          scale={3}
          speaker={answering[bot.id]?.speaker}
          mood={answering[bot.id]?.mood}
        />
        <span className="name">{bot.name}</span>
        <BotDot bot={bot} current={current} />
      </a>
      <button
        type="button"
        className="more-btn"
        aria-label={t("shell.menu.options", { name: bot.name })}
        aria-expanded={pop.open}
        onClick={() => pop.setOpen(!pop.open)}
      >
        <MoreHorizontal size={15} />
      </button>
      {pop.open ? (
        <BotMenu
          bot={bot}
          groups={groups}
          changed={changed}
          newGroup={newGroup}
          close={() => pop.setOpen(false)}
          popRef={pop.popRef}
        />
      ) : null}
    </li>
  );
}

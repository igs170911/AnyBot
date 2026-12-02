import { Menu } from "lucide-react";
import {
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { api, type Bot, type Group } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import { go } from "../../lib/router";
import { Rail, VIEWS } from "./Rail";
import { railOrder } from "./railState";
import { useAnswering } from "./useAnswering";

export type RailSlots = {
  search: (ctx: { bots: Bot[]; close: () => void }) => ReactNode;
  threads: (ctx: {
    bot: Bot | undefined;
    thread?: number;
    close: () => void;
  }) => ReactNode;
};

export function ChatShell(props: {
  view: string;
  botId?: number;
  threadId?: number;
  seq?: number;
  onLoggedOut: () => void;
  rail: RailSlots;
  chat: (bot: Bot, thread?: number, seq?: number) => ReactNode;
  title: (bot: Bot, thread?: number) => ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const answering = useAnswering();
  const [bots, setBots] = useState<Bot[] | null>(null);
  const [groups, setGroups] = useState<Group[]>([]);
  // Answers can arrive out of order: only the newest request may set state.
  const latest = useRef(0);
  const reload = useCallback(() => {
    const mine = ++latest.current;
    const fresh = () => mine === latest.current;
    api
      .bots()
      .then((b) => fresh() && setBots(b))
      .catch(() => setBots((old) => old ?? []));
    api
      .groups()
      .then((g) => fresh() && setGroups(g))
      .catch(() => {});
  }, []);
  useEffect(reload, [reload]);
  // Look again when a message lands (activity order) or a Bot or section changes.
  useEffect(
    () =>
      onServerEvent((ev) => {
        const k = ev.kind;
        if (k === "text.done" || k === "chat.user") reload();
        if (k.startsWith("bot.") || k.startsWith("group.")) reload();
      }),
    [reload],
  );
  // Cmd/Ctrl+1..9 jump to the first nine Bots, in the order the rail shows.
  useEffect(() => {
    const order = railOrder(bots ?? [], groups);
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.shiftKey || e.altKey) return;
      const target = /^[1-9]$/.test(e.key) ? order[Number(e.key) - 1] : null;
      if (!target) return;
      e.preventDefault();
      go(`#/chat/${target.id}`);
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [bots, groups]);
  const bot = bots?.find((b) => b.id === props.botId);
  const title = VIEWS.find((v) => v.id === props.view)?.label ?? "";
  let center: ReactNode = null;
  if (bot) center = props.chat(bot, props.threadId, props.seq);
  else if (bots)
    center = (
      <div className="empty">
        {bots.length === 0 ? "還沒有 Bot，先到管理新增一個" : "選一個 Bot 開始"}
      </div>
    );
  return (
    <div className="app">
      <Rail
        view={props.view}
        bots={bots ?? []}
        answering={answering}
        groups={groups}
        current={props.botId}
        changed={reload}
        open={open}
        close={() => setOpen(false)}
        onLoggedOut={props.onLoggedOut}
        search={props.rail.search({
          bots: bots ?? [],
          close: () => setOpen(false),
        })}
        threads={props.rail.threads({
          bot,
          thread: props.threadId,
          close: () => setOpen(false),
        })}
      />
      <main className="main">
        <header className="top">
          <button
            type="button"
            className="menu-btn"
            aria-label="選單"
            onClick={() => setOpen(true)}
          >
            <Menu size={20} />
          </button>
          {bot ? (
            props.title(bot, props.threadId)
          ) : (
            <span className="title">{title || "AnyBot"}</span>
          )}
        </header>
        {center}
      </main>
    </div>
  );
}

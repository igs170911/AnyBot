import { Menu } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { api, type Bot } from "../../lib/api";
import { Rail, VIEWS } from "./Rail";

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
  rail: RailSlots;
  chat: (bot: Bot, thread?: number, seq?: number) => ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const [bots, setBots] = useState<Bot[] | null>(null);
  useEffect(() => {
    api
      .bots()
      .then(setBots)
      .catch(() => setBots([]));
  }, []);
  const bot = bots?.find((b) => b.id === props.botId);
  const title =
    bot?.name ?? VIEWS.find((v) => v.id === props.view)?.label ?? "";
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
        current={props.botId}
        open={open}
        close={() => setOpen(false)}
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
          <span className="title">{title || "AnyBot"}</span>
        </header>
        {center}
      </main>
    </div>
  );
}

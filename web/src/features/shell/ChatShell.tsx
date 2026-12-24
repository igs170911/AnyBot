import { ChevronLeft } from "lucide-react";
import {
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { useT } from "../../i18n";
import { api, type Bot, type Group } from "../../lib/api";
import { botHref } from "../../lib/botHref";
import { onServerEvent } from "../../lib/eventStream";
import { setMentionBots } from "../../lib/mentions";
import { onRead } from "../../lib/readMarks";
import { go } from "../../lib/router";
import { ErrorNote } from "../../ui/ErrorNote";
import { RowButton } from "../../ui/RowButton";
import { PHONE, useMedia } from "../../ui/useMedia";
import { useLastBot } from "./lastBot";
import { MorePage } from "./MorePage";
import { PhoneHome } from "./PhoneHome";
import { PhoneTabs, tabOf } from "./PhoneTabs";
import { Rail } from "./Rail";
import { railOrder } from "./railState";
import { useAnswering } from "./useAnswering";
import { useLanding } from "./useLanding";

const SETTLE_MS = 250;

export function ChatShell(props: {
  view: string;
  botId?: number;
  detail?: boolean;
  /** It fills the window with a tool of its own (the workflow canvas): no tab bar on a phone. */
  tool?: boolean;
  threadId?: number;
  seq?: number;
  /** AnyBot was just opened and no page is chosen yet: open 「現在」 when something waits. */
  landing: boolean;
  /** A page is chosen (or there was nothing to choose). */
  onLanded: () => void;
  onLoggedOut: () => void;
  chat: (bot: Bot, thread?: number, seq?: number) => ReactNode;
  title: (bot: Bot, thread?: number) => ReactNode;
  /** A full-window page of the rail (任務, 檔案), or null for a view without one. */
  page: (view: string, bots: Bot[]) => ReactNode;
}) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const phone = useMedia(PHONE);
  // The breakpoint changed (a window resized across it): a closed drawer on a
  // phone, the normal rail on a computer, and no slide in between.
  const [snapped, setSnapped] = useState(phone);
  const [snap, setSnap] = useState(false);
  if (snapped !== phone) {
    setSnapped(phone);
    setOpen(false);
    setSnap(true);
  }
  useEffect(() => {
    if (!snap) return;
    const id = requestAnimationFrame(() =>
      requestAnimationFrame(() => setSnap(false)),
    );
    return () => cancelAnimationFrame(id);
  }, [snap]);
  const answering = useAnswering();
  const [bots, setBots] = useState<Bot[] | null>(null);
  const [groups, setGroups] = useState<Group[]>([]);
  const [failed, setFailed] = useState(false);
  // Answers can arrive out of order: only the newest request may set state.
  const latest = useRef(0);
  const reload = useCallback(() => {
    const mine = ++latest.current;
    const fresh = () => mine === latest.current;
    api
      .bots()
      .then((b) => {
        if (!fresh()) return;
        setBots(b);
        setFailed(false);
      })
      .catch(() => {
        // not "you have no Bots": the list could not be read
        setBots((old) => old ?? []);
        setFailed(true);
      });
    api
      .groups()
      .then((g) => fresh() && setGroups(g))
      .catch(() => {});
  }, []);
  useEffect(reload, [reload]);
  // the names a 「@名字」 in a message may mean; deleted Bots are asked for once
  const [gone, setGone] = useState<Bot[]>([]);
  const loadGone = useCallback(() => {
    api
      .bots(true)
      .then(setGone)
      .catch(() => {});
  }, []);
  useEffect(loadGone, [loadGone]);
  useEffect(
    () =>
      onServerEvent((ev) => {
        if (ev.kind === "bot.deleted" || ev.kind === "bot.restored") loadGone();
      }),
    [loadGone],
  );
  useEffect(() => {
    if (bots) setMentionBots(bots, gone);
  }, [bots, gone]);
  // Opening a thread reads it: look again so the blue dot of its Bot goes away.
  const thread = props.threadId;
  useEffect(() => {
    if (thread !== undefined) reload();
  }, [thread, reload]);
  // what was read no longer says 「沒做完」 or shows a blue dot
  // (only then: a new list draws the whole page again)
  const listed = useRef(bots);
  listed.current = bots;
  useEffect(
    () =>
      onRead((read) => {
        const says = listed.current?.find(
          (b) => b.state?.thread_id === read,
        )?.state;
        if (says?.need === "failed" || says?.need === "unread") reload();
      }),
    [reload],
  );
  // Look again when a message lands (activity order) or a Bot or section changes.
  // A Bot at work sends many of these in a row: ask once after they settle.
  useEffect(() => {
    let timer: number | undefined;
    const soon = () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(reload, SETTLE_MS);
    };
    const off = onServerEvent((ev) => {
      const k = ev.kind;
      // activity order; the yellow dot (a card opened or was answered, the turn ended)
      if (
        k === "text.done" ||
        k === "chat.user" ||
        k === "turn.ended" ||
        k.startsWith("gate.") ||
        k.startsWith("loop.") ||
        k.startsWith("bot.") ||
        k.startsWith("group.")
      )
        soon();
    });
    return () => {
      window.clearTimeout(timer);
      off();
    };
  }, [reload]);
  // Cmd/Ctrl+1..9 jump to the first nine Bots, in the order the rail shows.
  useEffect(() => {
    const order = railOrder(bots ?? [], groups);
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.shiftKey || e.altKey) return;
      const target = /^[1-9]$/.test(e.key) ? order[Number(e.key) - 1] : null;
      if (!target) return;
      e.preventDefault();
      go(botHref(target));
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [bots, groups]);
  const bot = bots?.find((b) => b.id === props.botId);
  const atHome =
    props.botId === undefined && (props.view === "" || props.view === "chat");
  useLanding({ want: props.landing, atHome, landed: props.onLanded });
  useLastBot({
    bots,
    open: bot?.id,
    want: !phone && atHome && !props.landing,
  });
  const page = bot ? null : props.view === "more" ? (
    <MorePage />
  ) : (
    props.page(props.view, bots ?? [])
  );
  let center: ReactNode = null;
  if (bot) center = props.chat(bot, props.threadId, props.seq);
  else if (page) center = page;
  else if (bots)
    center = (
      <div className="empty">
        {failed && bots.length === 0 ? (
          <ErrorNote text={t("bots.loadFailed")} retry={reload} />
        ) : bots.length === 0 ? (
          t("shell.noBotsManage")
        ) : (
          t("shell.pickBot")
        )}
      </div>
    );
  // a phone with no chat open shows the Bot list instead of an empty page
  // (nothing until the list is read: the computer's layout would flash by, search box and all)
  if (phone && !bot && atHome) {
    return (
      <div className="app">
        <main className="main">
          {bots ? (
            <PhoneHome
              bots={bots}
              answering={answering}
              changed={reload}
              onLoggedOut={props.onLoggedOut}
            />
          ) : null}
        </main>
      </div>
    );
  }
  const tabs = phone && page && !props.detail && !props.tool;
  return (
    <div className="app">
      <Rail
        view={props.view}
        bots={bots ?? []}
        answering={answering}
        groups={groups}
        current={props.botId}
        thread={props.threadId}
        changed={reload}
        open={open}
        snap={snap}
        close={() => setOpen(false)}
        onLoggedOut={props.onLoggedOut}
      />
      <main className="main">
        {/* a page has its own header: on a computer this row would only be an empty band */}
        {!props.detail && !tabs && (
          <header className={bot || !page ? "top" : "top page-top"}>
            <RowButton
              className="menu-btn"
              aria-label={t("shell.backToBots")}
              onClick={() =>
                phone && (bot || page) ? go("#/") : setOpen(true)
              }
            >
              <ChevronLeft size={22} />
            </RowButton>
            {bot ? (
              props.title(bot, props.threadId)
            ) : page ? null : (
              <span className="title">AnyBot</span>
            )}
          </header>
        )}
        {center}
        {tabs ? <PhoneTabs on={tabOf(props.view)} /> : null}
      </main>
    </div>
  );
}

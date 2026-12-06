import {
  FolderOpen,
  MessageCircle,
  Settings,
  SquarePen,
  Upload,
} from "lucide-react";
import { useEffect, useState } from "react";
import { ChatFace } from "../../avatar/ChatFace";
import { useT } from "../../i18n";
import { api, type Bot, type SearchHit } from "../../lib/api";
import { useInstall } from "../../lib/install";
import { plainText } from "../../lib/plainText";
import { useUpdateAvailable } from "../../lib/updateDot";
import { botPack } from "../../ui/useBotPack";
import { InstallCard } from "../pwa/InstallCard";
import { InstallDialog } from "../pwa/InstallDialog";
import { NewDialog } from "./NewDialog";
import { ago, filterRows } from "./phoneState";
import { byActivity } from "./railState";
import type { Answering } from "./useAnswering";
import { YouMenu } from "./YouMenu";
import "./phone.css";
import { Dot } from "../../ui/Dot";
import { IconButton } from "../../ui/IconButton";
import { SearchField } from "../../ui/SearchField";

const WAIT_MS = 250;

function Row({
  bot,
  bots,
  answering,
}: {
  bot: Bot;
  bots: Bot[];
  answering: Answering;
}) {
  const t = useT();
  const dot = bot.waiting ? "wait" : bot.unread ? "unread" : null;
  return (
    <li>
      <a href={`#/chat/${bot.id}`} className="ph-row">
        <ChatFace
          bot={bot}
          bots={bots}
          scale={2.5}
          speaker={answering[bot.id]?.speaker}
          mood={answering[bot.id]?.mood}
        />
        <span className="ph-text">
          <b>{bot.name}</b>
          <span className="sub">
            {bot.last_line
              ? plainText(bot.last_line)
              : t("shell.phone.neverChatted")}
          </span>
        </span>
        <span className="ph-meta">
          <span className="sub">
            {bot.last_active_ms ? ago(bot.last_active_ms) : ""}
          </span>
          {dot ? (
            <span
              className={`bot-dot ${dot}`}
              role="img"
              aria-label={
                dot === "wait" ? t("shell.dot.waiting") : t("shell.dot.unread")
              }
            />
          ) : (
            <span className="dot-slot" aria-hidden="true" />
          )}
        </span>
      </a>
    </li>
  );
}

/** Conversations whose title or text matches the words typed. */
function useHits(q: string): SearchHit[] {
  const [hits, setHits] = useState<SearchHit[]>([]);
  useEffect(() => {
    const text = q.trim();
    if (text === "") {
      setHits([]);
      return;
    }
    let alive = true;
    const timer = window.setTimeout(() => {
      api
        .search(text)
        .then((r) => alive && setHits(r))
        .catch(() => {});
    }, WAIT_MS);
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [q]);
  return hits;
}

/** The phone's home: every Bot as a row, like a chat list; the tab bar below. */
export function PhoneHome({
  bots,
  answering,
  changed,
  onLoggedOut,
}: {
  bots: Bot[];
  answering: Answering;
  changed: () => void;
  onLoggedOut: () => void;
}) {
  const t = useT();
  const update = useUpdateAvailable();
  const install = useInstall();
  const [q, setQ] = useState("");
  const [making, setMaking] = useState(false);
  const hits = useHits(q);
  const rows = filterRows(byActivity(bots), q);
  const name = (id: number) => bots.find((b) => b.id === id)?.name ?? "";
  return (
    <div className="ph">
      <header className="ph-head">
        <h1>AnyBot</h1>
        <YouMenu install={install} loggedOut={onLoggedOut} />
        <IconButton
          onClick={() => void botPack(changed).importFile()}
          icon={Upload}
          label={t("ui.pack.importPhone")}
        />
        <IconButton
          onClick={() => setMaking(true)}
          icon={SquarePen}
          label={t("shell.add")}
        />
      </header>
      <SearchField label={t("shell.phone.search")} value={q} onChange={setQ} />
      <div className="ph-list">
        {bots.length === 0 ? (
          <p className="empty">{t("shell.phone.noBots")}</p>
        ) : (
          <ul>
            {rows.map((b) => (
              <Row key={b.id} bot={b} bots={bots} answering={answering} />
            ))}
          </ul>
        )}
        {hits.length > 0 ? (
          <>
            <h2 className="ph-sec">{t("shell.phone.threads")}</h2>
            <ul aria-label={t("shell.phone.results")}>
              {hits.map((h) => (
                <li key={`${h.thread_id}-${h.seq}`}>
                  <a
                    className="ph-hit"
                    href={`#/chat/${h.bot_id}/${h.thread_id}${h.seq ? `/${h.seq}` : ""}`}
                  >
                    <b>
                      {name(h.bot_id)} ／ {h.thread_title}
                    </b>
                    <span className="sub">{plainText(h.snippet)}</span>
                  </a>
                </li>
              ))}
            </ul>
          </>
        ) : null}
      </div>
      <InstallCard install={install} />
      <nav className="ph-tabs" aria-label={t("shell.phone.tabs")}>
        <a href="#/" className="on" aria-current="page">
          <MessageCircle size={22} />
          {t("shell.phone.chat")}
        </a>
        <a href="#/outputs">
          <FolderOpen size={22} />
          {t("shell.views.outputs")}
        </a>
        <a href="#/manage/bot">
          <Settings size={22} />
          {t("shell.manage")}
          {update ? <Dot label={t("update.dot")} /> : null}
        </a>
      </nav>
      <InstallDialog install={install} />
      {making ? (
        <NewDialog
          start="bot"
          bots={bots}
          close={() => setMaking(false)}
          changed={changed}
        />
      ) : null}
    </div>
  );
}

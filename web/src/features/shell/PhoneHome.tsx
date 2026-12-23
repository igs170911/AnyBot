import { SquarePen, Upload } from "lucide-react";
import { useState } from "react";
import { ChatFace } from "../../avatar/ChatFace";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { botHref } from "../../lib/botHref";
import { useInstall } from "../../lib/install";
import { botPack } from "../../ui/useBotPack";
import { BotDot } from "./BotDot";
import { BotLine, BotTime } from "./BotLine";
import { FoundThreads } from "./FoundThreads";
import { InstallCard } from "./InstallCard";
import { InstallDialog } from "./InstallDialog";
import { NewDialog } from "./NewDialog";
import { PhoneTabs } from "./PhoneTabs";
import { filterRows } from "./phoneState";
import { byActivity } from "./railState";
import type { Answering } from "./useAnswering";
import { useFound } from "./useFound";
import { useMinute } from "./useMinute";
import { YouMenu } from "./YouMenu";
import "./phone.css";
import { IconButton } from "../../ui/IconButton";
import { SearchField } from "../../ui/SearchField";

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
  return (
    <li>
      <a href={botHref(bot)} className="ph-row">
        <ChatFace
          bot={bot}
          bots={bots}
          scale={2.5}
          speaker={answering[bot.id]?.speaker}
          mood={answering[bot.id]?.mood}
        />
        <span className="ph-text">
          <b>{bot.name}</b>
          <BotLine bot={bot} empty={t("shell.phone.neverChatted")} />
        </span>
        <span className="ph-meta">
          <BotTime bot={bot} />
          <span className="dot-slot">
            <BotDot bot={bot} />
          </span>
        </span>
      </a>
    </li>
  );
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
  const install = useInstall();
  const [q, setQ] = useState("");
  const [making, setMaking] = useState(false);
  const found = useFound(q);
  useMinute();
  const rows = filterRows(byActivity(bots), q);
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
      <SearchField label={t("shell.find.label")} value={q} onChange={setQ} />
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
        <FoundThreads found={found} bots={bots} others={rows.length > 0} />
      </div>
      <InstallCard install={install} />
      <PhoneTabs on="bots" />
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

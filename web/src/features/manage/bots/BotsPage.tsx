import { Plus, SlidersHorizontal, Undo2 } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useState } from "react";
import { ChatFace } from "../../../avatar/ChatFace";
import { t, useT } from "../../../i18n";
import { ApiError, api, type Bot } from "../../../lib/api";
import { FILTER_FROM, matchBots } from "../../../lib/botFilter";
import { isEscape } from "../../../lib/ime";
import { go } from "../../../lib/router";
import { BotPage } from "./BotPage";
import { daysLeft } from "./daysLeft";
import "./bots.css";
import { Button } from "../../../ui/Button";
import { ErrorNote } from "../../../ui/ErrorNote";
import { ListRow } from "../../../ui/ListRow";
import { Page } from "../../../ui/Page";
import { RowActions } from "../../../ui/RowActions";
import { SearchField } from "../../../ui/SearchField";
import { Skeleton } from "../../../ui/Skeleton";
import { TileCard } from "../../../ui/TileCard";

/** The rail's 新增 dialog, put in by the app: there is only one way to make a Bot. */
export type NewBotSlot = (p: {
  bots: Bot[];
  close: () => void;
  changed: () => void;
}) => ReactNode;

function Grid({
  newBot,
  openNew,
  q,
  setQ,
}: {
  newBot: NewBotSlot;
  openNew: boolean;
  q: string;
  setQ: (q: string) => void;
}) {
  useT();
  const [bots, setBots] = useState<Bot[] | null>(null);
  const [gone, setGone] = useState<Bot[]>([]);
  const [adding, setAdding] = useState(openNew);
  const [error, setError] = useState("");

  const reload = useCallback(async () => {
    try {
      setBots(await api.bots());
      setGone(await api.bots(true));
      setError("");
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("bots.loadFailed"));
    }
  }, []);
  useEffect(() => {
    void reload();
  }, [reload]);

  async function restore(id: number) {
    try {
      await api.restoreBot(id);
      await reload();
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("bots.restoreFailed"));
    }
  }

  return (
    <Page
      title="Bot"
      actions={
        <Button onClick={() => setAdding(true)}>
          <Plus size={16} />
          {t("bots.newBot")}
        </Button>
      }
    >
      {error ? <ErrorNote text={error} retry={() => void reload()} /> : null}
      {bots === null && !error ? <Skeleton rows={4} /> : null}
      {bots && bots.length > FILTER_FROM && (
        <SearchField
          label={t("shell.filter")}
          value={q}
          onChange={setQ}
          onKeyDown={(e) => {
            if (isEscape(e)) setQ("");
          }}
        />
      )}
      {bots && (
        <ul className="bot-grid">
          {matchBots(bots, q).map((b) => (
            <li key={b.id}>
              <TileCard
                name={b.name}
                note={b.description}
                href={`#/manage/bot/${b.id}`}
              >
                <ChatFace bot={b} bots={bots} scale={5} />
              </TileCard>
            </li>
          ))}
          <li>
            <TileCard
              name={t("bots.defaultAll")}
              note={t("bots.defaultNote")}
              href="#/manage/bot/default"
            >
              <SlidersHorizontal size={28} />
            </TileCard>
          </li>
        </ul>
      )}
      {gone.length > 0 && (
        <div>
          {gone.map((b) => (
            <ListRow
              key={b.id}
              title={t("bots.deleted", { name: b.name })}
              meta={[
                b.purge_at_ms
                  ? t("bots.daysLeft", {
                      n: daysLeft(b.purge_at_ms, Date.now()),
                    })
                  : undefined,
              ]}
              actions={
                <RowActions
                  primary={{
                    icon: Undo2,
                    label: t("bots.restore"),
                    onClick: () => void restore(b.id),
                  }}
                />
              }
            />
          ))}
        </div>
      )}
      {adding &&
        newBot({
          bots: bots ?? [],
          close: () => {
            setAdding(false);
            if (openNew) go("#/manage/bot");
          },
          changed: () => void reload(),
        })}
    </Page>
  );
}

export function BotsPage({
  sub,
  newBot,
}: {
  sub?: string;
  newBot: NewBotSlot;
}) {
  const [q, setQ] = useState("");
  if (sub && sub !== "new") return <BotPage key={sub} who={sub} />;
  return (
    <Grid newBot={newBot} q={q} setQ={setQ} key={sub} openNew={sub === "new"} />
  );
}

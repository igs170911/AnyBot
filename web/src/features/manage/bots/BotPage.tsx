import { MessageSquare } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { t, useT } from "../../../i18n";
import { api, type Bot, type BotDetail, type BotPatch } from "../../../lib/api";
import { go } from "../../../lib/router";
import { AbilityCards } from "../../../ui/AbilityCards";
import { useBotDelete } from "../../../ui/BotDelete";
import { Button } from "../../../ui/Button";
import { useBotSettings } from "../../../ui/botSettings";
import { ChangeHistory } from "../../../ui/ChangeHistory";
import { ErrorNote } from "../../../ui/ErrorNote";
import { ModelCard } from "../../../ui/ModelCard";
import { Page } from "../../../ui/Page";
import { Section } from "../../../ui/Section";
import { Skeleton } from "../../../ui/Skeleton";
import { TextArea } from "../../../ui/TextArea";
import { reasonOf, saving } from "../../../ui/toastStore";
import { botPack } from "../../../ui/useBotPack";
import { useEditable } from "../../../ui/useEditable";
import { RulesPanel } from "../gate/RulesPanel";
import { AdvancedCard } from "./AdvancedCard";
import { BotHeader, DefaultHeader } from "./BotHeader";
import { FaceDialog } from "./FaceDialog";
import { GroupMembers } from "./GroupMembers";
import { MachinesCard } from "./MachinesCard";

function Instructions({
  value,
  save,
}: {
  value: string;
  save: (text: string) => void;
}) {
  useT();
  const { text, type, sent } = useEditable(value);
  return (
    <Section title={t("bots.instructions")}>
      <TextArea
        className="serif"
        aria-label={t("bots.instructions")}
        value={text}
        rows={4}
        onChange={(e) => type(e.target.value)}
        onBlur={() => {
          if (text === value) return;
          sent(text);
          save(text);
        }}
      />
    </Section>
  );
}

function Cards({ who, isDefault }: { who: string; isDefault: boolean }) {
  const { settings, error, set, reset, reload } = useBotSettings(who);
  const gateBot = isDefault ? 0 : Number(who);
  return (
    <>
      {settings && (
        <AbilityCards
          settings={settings}
          set={set}
          botId={isDefault ? undefined : Number(who)}
          capBot={gateBot}
        />
      )}
      {settings && <MachinesCard settings={settings} set={set} />}
      {settings && (
        <RulesPanel
          bot={gateBot}
          mode={String(settings["bot.permission_mode"]?.value ?? "rules")}
        />
      )}
      {settings && (
        <AdvancedCard
          settings={settings}
          isDefault={isDefault}
          set={set}
          reset={reset}
        />
      )}
      {error ? <ErrorNote text={error} retry={reload} /> : null}
    </>
  );
}

/** What only a group chat has: who is in it. */
function GroupBody({ chat }: { chat: BotDetail }) {
  const [bots, setBots] = useState<Bot[] | null>(null);
  const [error, setError] = useState("");
  const load = useCallback(() => {
    setError("");
    api
      .bots()
      .then(setBots)
      .catch((e: unknown) => setError(reasonOf(e)));
  }, []);
  useEffect(load, [load]);
  if (error) return <ErrorNote text={error} retry={load} />;
  if (!bots) return null;
  return <GroupMembers chat={chat.id} bots={bots} initial={chat.members} />;
}

/** One Bot, or the shared default when `who` is `default`. */
export function BotPage({ who }: { who: string }) {
  useT();
  const isDefault = who === "default";
  const [bot, setBot] = useState<BotDetail | null>(null);
  const [error, setError] = useState("");
  const [face, setFace] = useState(false);
  const del = useBotDelete({
    deleted: () => go("#/manage/bot"),
    restored: (id) => go(`#/manage/bot/${id}`),
  });
  // putting a change back makes the values below read themselves again
  const [rev, setRev] = useState(0);
  const pack = botPack(() => {});

  const loadBot = useCallback(() => {
    if (isDefault) return;
    setError("");
    api
      .bot(Number(who))
      .then((b) => {
        setBot(b);
        setError("");
      })
      .catch(() => setError(t("bots.notFound")));
  }, [who, isDefault]);

  useEffect(loadBot, [loadBot]);

  // one save after another: the newest answer is the one that stays
  const queue = useRef<Promise<unknown>>(Promise.resolve());
  function save(patch: BotPatch) {
    if (!bot) return;
    queue.current = queue.current.then(() =>
      saving(async () => {
        const next = await api.updateBot(bot.id, patch);
        setBot(next);
        return next;
      }),
    );
  }

  return (
    <Page
      kind="settings"
      back={{ label: "Bot", href: "#/manage/bot" }}
      actions={
        !isDefault && bot ? (
          <Button size="sm" onClick={() => go(`#/chat/${bot.id}`)}>
            <MessageSquare size={16} />
            {t("bots.chatWith")}
          </Button>
        ) : undefined
      }
    >
      <div className="bot-page">
        {isDefault && <DefaultHeader />}
        {bot && (
          <BotHeader
            bot={bot}
            rename={(name) => save({ name })}
            setDescription={(description) => save({ description })}
            editFace={() => setFace(true)}
            togglePin={() => save({ pinned: !bot.pinned })}
            copy={() => void pack.copy(bot)}
            exportFile={() => void pack.exportFile(bot)}
            remove={() => del.ask(bot)}
          />
        )}
        {!isDefault && !bot && !error ? <Skeleton rows={4} /> : null}
        {error ? <ErrorNote text={error} retry={loadBot} /> : null}
        {bot?.kind === "group" && <GroupBody chat={bot} />}
        {bot && bot.kind !== "group" && (
          <Instructions
            value={bot.instructions}
            save={(instructions) => save({ instructions })}
          />
        )}
        {bot && bot.kind !== "group" && (
          <ModelCard id={bot.id} initial={bot.models} />
        )}
        {(isDefault || (bot && bot.kind !== "group")) && (
          <Cards key={rev} who={who} isDefault={isDefault} />
        )}
        {bot && bot.kind !== "group" && (
          <ChangeHistory
            load={() => api.botHistory(bot.id)}
            reverted={() => {
              setRev((n) => n + 1);
              api
                .bot(bot.id)
                .then(setBot)
                .catch(() => {});
            }}
          />
        )}
        {face && bot && (
          <FaceDialog
            face={bot.face}
            name={bot.name}
            close={() => setFace(false)}
            save={(f) => {
              setFace(false);
              save({ face: f });
            }}
          />
        )}
        {del.dialog}
      </div>
    </Page>
  );
}

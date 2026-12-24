import { useCallback, useEffect, useRef, useState } from "react";
import { t, useT } from "../../../i18n";
import { api, type Bot, type BotDetail, type BotPatch } from "../../../lib/api";
import { go, useRoute } from "../../../lib/router";
import { AbilityCards } from "../../../ui/AbilityCards";
import { useBotSettings } from "../../../ui/botSettings";
import { ChangeHistory } from "../../../ui/ChangeHistory";
import { ErrorNote } from "../../../ui/ErrorNote";
import { ModelCard } from "../../../ui/ModelCard";
import { Page } from "../../../ui/Page";
import { Section } from "../../../ui/Section";
import { Segmented } from "../../../ui/Segmented";
import { Skeleton } from "../../../ui/Skeleton";
import { TextArea } from "../../../ui/TextArea";
import { reasonOf, saving } from "../../../ui/toastStore";
import { deleteBot } from "../../../ui/undoDelete";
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
        rows={3}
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

/** The settings of a Bot by how often they are needed. */
type Tab = "main" | "rules" | "more";
const TABS: Tab[] = ["main", "rules", "more"];

/** The end of a link to 「能做什麼」 (`#/manage/bot/3/can`): the first tab, scrolled to that card. */
const CAN = "can";

/** The open tab is in the address (`#/manage/bot/3/rules`), so a link and 「上一頁」 keep it. */
function useTab(who: string): [Tab, (tab: Tab) => void] {
  const route = useRoute();
  const at = route.page === "manage" ? route.tab : undefined;
  return [
    TABS.find((x) => x === at) ?? "main",
    (tab) => go(`#/manage/bot/${who}${tab === "main" ? "" : `/${tab}`}`),
  ];
}

function Cards({
  who,
  isDefault,
  tab,
}: {
  who: string;
  isDefault: boolean;
  tab: Tab;
}) {
  const { settings, error, set, reset, reload } = useBotSettings(who);
  const gateBot = isDefault ? 0 : Number(who);
  const route = useRoute();
  const wanted = route.page === "manage" && route.tab === CAN && !!settings;
  const abilities = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (wanted) abilities.current?.scrollIntoView({ block: "start" });
  }, [wanted]);
  return (
    <>
      {settings && tab === "main" ? (
        <div ref={abilities}>
          <AbilityCards
            settings={settings}
            set={set}
            botId={isDefault ? undefined : Number(who)}
            capBot={gateBot}
          />
        </div>
      ) : null}
      {settings && tab === "rules" ? (
        <RulesPanel
          bot={gateBot}
          mode={String(settings["bot.permission_mode"]?.value ?? "rules")}
        />
      ) : null}
      {settings && tab === "more" ? (
        <>
          <AdvancedCard
            settings={settings}
            isDefault={isDefault}
            set={set}
            reset={reset}
          />
          <MachinesCard settings={settings} set={set} />
        </>
      ) : null}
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
  const [tab, setTab] = useTab(who);
  const isDefault = who === "default";
  const [bot, setBot] = useState<BotDetail | null>(null);
  const [error, setError] = useState("");
  const [face, setFace] = useState(false);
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

  // a group chat has members instead of settings of its own
  const single = bot && bot.kind !== "group" ? bot : null;
  return (
    <Page kind="settings" back={{ label: "Bot", href: "#/manage/bot" }}>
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
            remove={() =>
              void deleteBot(bot, {
                gone: () => go("#/manage/bot"),
                back: () => go(`#/manage/bot/${bot.id}`),
              })
            }
          />
        )}
        {!isDefault && !bot && !error ? <Skeleton rows={4} /> : null}
        {error ? <ErrorNote text={error} retry={loadBot} /> : null}
        {bot?.kind === "group" && <GroupBody chat={bot} />}
        {isDefault || single ? (
          <Segmented<Tab>
            label={t("bots.tabsLabel")}
            value={tab}
            options={TABS.map((x) => ({
              value: x,
              label: t(`bots.tabs.${x}`),
            }))}
            onChange={setTab}
          />
        ) : null}
        {single && tab === "main" ? (
          <Instructions
            value={single.instructions}
            save={(instructions) => save({ instructions })}
          />
        ) : null}
        {single && tab === "main" ? (
          <ModelCard id={single.id} initial={single.models} />
        ) : null}
        {isDefault || single ? (
          <Cards key={rev} who={who} isDefault={isDefault} tab={tab} />
        ) : null}
        {single && tab === "more" ? (
          <ChangeHistory
            shown
            load={() => api.botHistory(single.id)}
            reverted={() => {
              setRev((n) => n + 1);
              api
                .bot(single.id)
                .then(setBot)
                .catch(() => {});
            }}
          />
        ) : null}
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
      </div>
    </Page>
  );
}

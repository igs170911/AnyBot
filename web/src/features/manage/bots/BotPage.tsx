import { useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import { api, type Bot, type BotDetail, type BotPatch } from "../../../lib/api";
import { go } from "../../../lib/router";
import { AbilityCards } from "../../../ui/AbilityCards";
import { Button } from "../../../ui/Button";
import { useBotSettings } from "../../../ui/botSettings";
import { ChangeHistory } from "../../../ui/ChangeHistory";
import { ModelCard } from "../../../ui/ModelCard";
import { saving } from "../../../ui/toastStore";
import { botPack } from "../../../ui/useBotPack";
import { RulesPanel } from "../gate/RulesPanel";
import { AdvancedCard } from "./AdvancedCard";
import { BackLink, BotHeader, DefaultHeader } from "./BotHeader";
import { FaceDialog } from "./FaceDialog";
import { GroupMembers } from "./GroupMembers";

function Instructions({
  value,
  save,
}: {
  value: string;
  save: (text: string) => void;
}) {
  useT();
  const [text, setText] = useState(value);
  return (
    <section className="card">
      <h3>{t("bots.instructions")}</h3>
      <textarea
        className="serif instructions"
        aria-label={t("bots.instructions")}
        value={text}
        rows={4}
        onChange={(e) => setText(e.target.value)}
        onBlur={() => text !== value && save(text)}
      />
    </section>
  );
}

function Cards({ who, isDefault }: { who: string; isDefault: boolean }) {
  const { settings, error, set, reset } = useBotSettings(who);
  return (
    <>
      {settings && <AbilityCards settings={settings} set={set} />}
      {settings && (
        <RulesPanel
          bot={isDefault ? 0 : Number(who)}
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
      {error && <p className="msg bad">{error}</p>}
    </>
  );
}

/** What only a group chat has: who is in it. */
function GroupBody({ chat }: { chat: BotDetail }) {
  const [bots, setBots] = useState<Bot[] | null>(null);
  useEffect(() => {
    api
      .bots()
      .then(setBots)
      .catch(() => setBots([]));
  }, []);
  if (!bots) return null;
  return <GroupMembers chat={chat.id} bots={bots} initial={chat.members} />;
}

function DeleteDialog({
  name,
  threads,
  cancel,
  confirm,
}: {
  name: string;
  threads: number;
  cancel: () => void;
  confirm: () => void;
}) {
  useT();
  return (
    <div className="overlay">
      <div className="dialog" role="dialog" aria-label={t("bots.delete")}>
        <h2>{t("bots.deleteAsk", { name })}</h2>
        <p className="sub">{t("bots.deleteBody", { n: threads })}</p>
        <div className="actions">
          <Button onClick={cancel}>{t("bots.cancel")}</Button>
          <Button variant="primary" onClick={confirm}>
            {t("bots.delete")}
          </Button>
        </div>
      </div>
    </div>
  );
}

/** One Bot, or the shared default when `who` is `default`. */
export function BotPage({ who }: { who: string }) {
  useT();
  const isDefault = who === "default";
  const [bot, setBot] = useState<BotDetail | null>(null);
  const [error, setError] = useState("");
  const [face, setFace] = useState(false);
  const [deleting, setDeleting] = useState(false);
  // putting a change back makes the values below read themselves again
  const [rev, setRev] = useState(0);
  const pack = botPack(() => {});

  useEffect(() => {
    if (isDefault) return;
    api
      .bot(Number(who))
      .then(setBot)
      .catch(() => setError(t("bots.notFound")));
  }, [who, isDefault]);

  async function save(patch: BotPatch) {
    if (!bot) return;
    const next = await saving(() => api.updateBot(bot.id, patch));
    if (next) setBot(next);
  }

  async function remove() {
    if (!bot) return;
    await api.deleteBot(bot.id).catch(() => setError(t("bots.deleteFailed")));
    go("#/manage/bot");
  }

  return (
    <div className="bot-page">
      <BackLink />
      {isDefault && <DefaultHeader />}
      {bot && (
        <BotHeader
          key={bot.name}
          bot={bot}
          rename={(name) => void save({ name })}
          editFace={() => setFace(true)}
          togglePin={() => void save({ pinned: !bot.pinned })}
          copy={() => void pack.copy(bot)}
          exportFile={() => void pack.exportFile(bot)}
          remove={() => setDeleting(true)}
        />
      )}
      {error && <p className="msg bad">{error}</p>}
      {bot?.kind === "group" && <GroupBody chat={bot} />}
      {bot && bot.kind !== "group" && (
        <Instructions
          key={bot.instructions}
          value={bot.instructions}
          save={(instructions) => void save({ instructions })}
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
            void save({ face: f });
          }}
        />
      )}
      {deleting && bot && (
        <DeleteDialog
          name={bot.name}
          threads={bot.threads}
          cancel={() => setDeleting(false)}
          confirm={() => void remove()}
        />
      )}
    </div>
  );
}

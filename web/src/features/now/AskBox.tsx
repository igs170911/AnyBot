import { ListPlus } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { ChatFace } from "../../avatar/ChatFace";
import { useT } from "../../i18n";
import { api, type Bot } from "../../lib/api";
import { freshId } from "../../lib/eventStream";
import { refreshNow } from "../../lib/nowStore";
import { go } from "../../lib/router";
import { PromptBox } from "../../ui/PromptBox";
import { Select } from "../../ui/Select";
import { reasonOf, toast } from "../../ui/toastStore";

/** The picture with its margin is 24px wide. */
const FACE = 24 / 28;

/** 「要做什麼？」: pick a Bot, say it, and the new conversation opens with it already at work; or keep it for later. */
export function AskBox({
  bots,
  text,
  setText,
  project,
}: {
  bots: Bot[];
  text: string;
  setText: (text: string) => void;
  /** The project folder it is to work in; null: the Bot's own. */
  project: string | null;
}) {
  const t = useT();
  const [picked, setPicked] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  // a send that failed keeps its conversation: trying again must not leave empty ones behind
  const made = useRef<{
    bot: number;
    project: string | null;
    thread: number;
  } | null>(null);
  useEffect(() => {
    api
      .getSetting("device.last_bot")
      .then((r) => setPicked((p) => p ?? (Number(r.value) || null)))
      .catch(() => {});
  }, []);
  const bot = bots.find((b) => b.id === picked) ?? bots[0];
  if (!bot) return null;
  const send = async () => {
    setBusy(true);
    try {
      if (made.current?.bot !== bot.id || made.current.project !== project)
        made.current = {
          bot: bot.id,
          project,
          thread: (await api.createThread(bot.id, project)).id,
        };
      const { thread } = made.current;
      await api.sendMessage(thread, freshId(), text, "queue");
      go(`#/chat/${bot.id}/${thread}`);
    } catch (e) {
      toast.problem(reasonOf(e));
      setBusy(false);
    }
  };
  const keep = async () => {
    setBusy(true);
    try {
      await api.createThread(bot.id, project, false, text);
      setText("");
      await refreshNow();
    } catch (e) {
      toast.problem(reasonOf(e));
    }
    setBusy(false);
  };
  return (
    <div className="now-ask">
      <PromptBox
        label={t("now.ask")}
        send={t("now.send")}
        value={text}
        onChange={setText}
        busy={busy}
        onSend={() => void send()}
        later={{
          icon: ListPlus,
          label: t("now.later"),
          onClick: () => void keep(),
        }}
      >
        <Select
          label={t("now.askWho")}
          value={String(bot.id)}
          options={bots.map((b) => ({
            value: String(b.id),
            label: b.name,
            lead: <ChatFace bot={b} bots={bots} scale={FACE} />,
          }))}
          soft
          onChange={(v) => setPicked(Number(v))}
          search={bots.length > 8}
        />
      </PromptBox>
    </div>
  );
}

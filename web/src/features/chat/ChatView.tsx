import { ArrowDown } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { t, useT } from "../../i18n";
import { api, type Bot } from "../../lib/api";
import { selectIn } from "../../lib/fillIn";
import { useFollowFlows } from "../../lib/flowBeside";
import type { Decision } from "../../lib/loopApi";
import { useMentionBots } from "../../lib/mentions";
import { markRead } from "../../lib/readMarks";
import { go } from "../../lib/router";
import { IconButton } from "../../ui/IconButton";
import { WidgetActions } from "../../ui/markdown/widget/WidgetActions";
import { activityText, runningStep } from "./activity";
import { BtwPanel } from "./BtwPanel";
import { Composer } from "./Composer";
import { ContextChip } from "./ContextChip";
import { ChangesDrawer } from "./changes/ChangesDrawer";
import { useRewind } from "./changes/useRewind";
import { lastUserText, moodOf, nowAnswering } from "./chatState";
import { EmptyState } from "./EmptyState";
import { followsAfter, type Place } from "./follow";
import { GoalPlanBar } from "./GoalPlanBar";
import { MachineBar } from "./MachineBar";
import { Messages } from "./Messages";
import { QuestionBar } from "./QuestionBar";
import { QueueList } from "./QueueList";
import { SelectPanel } from "./SelectPanel";
import { StatusText } from "./StatusText";
import { waitingCard } from "./stepState";
import { useBtw } from "./useBtw";
import { useChat } from "./useChat";
import { useDraft } from "./useDraft";
import { useErrorEnv } from "./useErrorEnv";
import { useLiveLine } from "./useLiveLine";
import { useMembers } from "./useMembers";
import { useMood } from "./useMood";
import { useOlder } from "./useOlder";
import { useProviderNames } from "./useProviderNames";
import { useVoiceChat } from "./useVoiceChat";
import { VoiceBar } from "./VoiceBar";
import "./chat.css";
import "./messages.css";
import { setScheduleDraft } from "../../lib/scheduleDraft";
import { useThreadProject } from "../../lib/threadProject";
import { useMachines } from "../../lib/useMachines";
import { Button } from "../../ui/Button";
import { ErrorNote } from "../../ui/ErrorNote";
import { PHONE, useMedia } from "../../ui/useMedia";

/** Screens above the bottom before 「到最新」 shows up. */
const FAR_SCREENS = 1;

export function ChatView({
  bot,
  threadId,
  seq,
}: {
  bot: Bot;
  threadId?: number;
  seq?: number;
}) {
  useT();
  const chat = useChat(bot.id, threadId);
  // the Bot changes a workflow: the canvas opens with this chat beside it (FR-wf-22)
  useFollowFlows(bot.id, chat.threadId, !useMedia(PHONE));
  const draft = useDraft(chat.threadId);
  const following = useRef(true);
  const place = useRef<Place>({ top: 0, max: 0 });
  // whoever sends wants to see the answer, wherever they had scrolled to
  const send: typeof chat.send = (...message) => {
    following.current = true;
    return chat.send(...message);
  };
  const { members } = useMembers(bot);
  const isGroup = bot.kind === "group";
  const stopTurn = () =>
    chat.stop().then((back) => {
      // What the turn never read goes back into the box, before what is there.
      if (back.length > 0)
        draft.set((prev) => [...back, prev].filter(Boolean).join("\n"));
    });
  const waiting = waitingCard(chat.state.items);
  const asked = waiting === "ask";
  const answer = (text: string) => chat.decide({ decision: "answer", text });
  const voice = useVoiceChat({
    threadId: chat.threadId,
    running: chat.state.running || chat.state.queued,
    onSend: (text, mode) =>
      void (asked ? answer(text) : send(text, mode, [], true)),
    onStop: () => void stopTurn(),
  });
  const btw = useBtw(chat.threadId);
  const everyone = useMentionBots();
  const askable = everyone.filter((b) => !b.gone && b.id !== bot.id);
  const { state } = chat;
  const mood = useMood(moodOf(state));
  const answering = nowAnswering(state);
  const lastSpeaker = [...state.items]
    .reverse()
    .find((i) => i.kind === "bot" && i.speaker !== null);
  const speaker = members.find((m) => m.id === answering?.speaker);
  // The face above the input is one member's: who is answering, else who spoke last.
  const shown =
    speaker ??
    members.find(
      (m) => lastSpeaker?.kind === "bot" && m.id === lastSpeaker.speaker,
    ) ??
    members[0];
  // scrolled a while up: a button takes the person back to the newest
  const [far, setFar] = useState(false);
  const scroller = useRef<HTMLDivElement>(null);
  const foot = useRef<HTMLDivElement>(null);
  const marked = useRef(0);
  const [selecting, setSelecting] = useState<string | null>(null);
  const [quote, setQuote] = useState<
    { text: string; who: string } | undefined
  >();

  // Tell the server how far this device has read, once the reply has settled.
  const settled = chat.ready && !state.running && !state.queued;
  const lastSeq = state.lastSeq;
  useEffect(() => {
    if (!settled || lastSeq === 0 || chat.threadId === null) return;
    if (marked.current >= lastSeq) return;
    marked.current = lastSeq;
    markRead(chat.threadId, lastSeq);
  }, [settled, lastSeq, chat.threadId]);

  const top = useOlder({ chat, seq, scroller, following });

  // Opening a thread with answers that arrived while away: go to the 「以下為未讀」 line.
  const toldUnread = useRef<number | null>(null);
  const { unreadSeq } = state;
  useEffect(() => {
    if (!chat.ready || unreadSeq === null || seq !== undefined) return;
    if (toldUnread.current === unreadSeq) return;
    const el = scroller.current?.querySelector<HTMLElement>("[data-unread]");
    if (!el) return;
    toldUnread.current = unreadSeq;
    following.current = false;
    el.scrollIntoView({ block: "start" });
  }, [chat.ready, unreadSeq, seq]);

  const fork = async (at: number) => {
    if (chat.threadId === null) return;
    try {
      const t = await api.forkThread(chat.threadId, at);
      go(`#/chat/${bot.id}/${t.id}`);
    } catch {
      /* the thread list shows nothing new; the user can try again */
    }
  };

  const service = useProviderNames();
  const errors = useErrorEnv(bot);
  const react = (at: number, emoji: string, on: boolean) => {
    if (chat.threadId === null) return;
    api.react(chat.threadId, at, emoji, on).catch(() => {});
  };

  const ops = {
    service,
    onSelect: setSelecting,
    onReact: react,
    idle: !state.running && !state.queued,
    onFork: fork,
    onQuote: (text: string, who?: string) =>
      setQuote({ text, who: who ?? bot.name }),
    onRegenerate: () => chat.regenerate(),
    onResend: () => chat.resend(),
    onFallback: () => chat.regenerate(true),
    errors,
    onDecide: (d: Decision) => void chat.decide(d),
    onResume: () => void chat.resume(),
    threadId: chat.threadId,
    onSchedule: (task: string) => {
      setScheduleDraft({ bot: bot.id, task });
      go("#/schedule");
    },
  };
  const project = useThreadProject(chat.threadId);
  const { rewind, dialog } = useRewind(chat.threadId, (text) =>
    draft.set((prev) => prev || text),
  );
  const step = runningStep(state.items);
  // the machine names the status line writes (activityText)
  useMachines();
  const liveLine = useLiveLine(chat.threadId, step);
  const summaries = state.items.filter((i) => i.kind === "summary").length;
  const statusOverride = liveLine.driving
    ? liveLine.text
    : speaker
      ? `${t("chat.status.answering", { name: speaker.name })}${
          answering?.nth != null && answering.total != null
            ? t("chat.status.answeringNth", {
                nth: answering.nth,
                total: answering.total,
              })
            : ""
        }`
      : asked
        ? t("shell.dot.waiting")
        : waiting
          ? t("chat.status.decide")
          : step
            ? activityText(step)
            : undefined;
  const moodIdle =
    mood === "idle" &&
    !liveLine.driving &&
    !statusOverride &&
    !liveLine.giveBack;

  return (
    <div
      className="chat"
      style={{ "--bot": bot.face.color } as React.CSSProperties}
    >
      {chat.threadId !== null && state.items.length > 0 ? (
        <ContextChip
          threadId={chat.threadId}
          refresh={`${state.running}:${summaries}:${state.items.length}`}
          busy={state.running || state.queued}
        />
      ) : null}
      <div
        ref={scroller}
        className="chat-scroll"
        onScroll={(e) => {
          const el = e.currentTarget;
          const gap = el.scrollHeight - el.scrollTop - el.clientHeight;
          const now = { top: el.scrollTop, max: el.scrollTop + gap };
          following.current = followsAfter(
            following.current,
            place.current,
            now,
          );
          place.current = now;
          setFar(gap > el.clientHeight * FAR_SCREENS);
        }}
      >
        <QuestionBar
          scroller={scroller}
          items={state.items}
          leave={() => {
            following.current = false;
          }}
        />
        <div className="chat-col">
          {state.hasMore ? (
            <div ref={top} className="older">
              {chat.olderError ? (
                <ErrorNote
                  text={t("chat.err.older", { why: chat.olderError })}
                  retry={chat.loadOlder}
                />
              ) : (
                t("chat.msg.older")
              )}
            </div>
          ) : null}
          {state.forkedFrom ? (
            <>
              <div className="inherited">
                <Messages
                  items={state.inherited}
                  members={members}
                  pending={[]}
                  botId={bot.id}
                  onRetry={() => {}}
                />
              </div>
              <a
                className="fork-note"
                href={`#/chat/${bot.id}/${state.forkedFrom.thread_id}/${state.forkedFrom.seq}`}
              >
                {t("chat.msg.forkedFrom", {
                  title: state.forkedFrom.title || t("chat.msg.newChat"),
                })}
              </a>
            </>
          ) : null}
          {chat.loadError ? (
            <ErrorNote
              text={t("chat.err.load", { why: chat.loadError })}
              retry={chat.reload}
            />
          ) : null}
          {chat.ready &&
          state.items.length === 0 &&
          state.pending.length === 0 &&
          !state.forkedFrom ? (
            <EmptyState
              bot={bot}
              threadId={chat.threadId}
              send={(text) => send(text, "queue")}
              fill={(text, select) => {
                draft.set(text);
                // after the box has drawn the new text
                requestAnimationFrame(() =>
                  selectIn(
                    foot.current?.querySelector(".composer textarea"),
                    select,
                  ),
                );
              }}
            />
          ) : null}
          <WidgetActions.Provider
            value={{ send: (text) => void send(text, "queue") }}
          >
            <Messages
              items={state.items}
              members={members}
              pending={state.pending}
              queue={state.queue}
              onRetry={(id) => chat.retry(id)}
              onDiscard={chat.discard}
              ops={project ? { ...ops, onRewind: rewind } : ops}
              unreadSeq={state.unreadSeq}
              botName={bot.name}
              botId={bot.id}
            />
          </WidgetActions.Provider>
          <div
            ref={(el) => {
              if (el && following.current) el.scrollIntoView({ block: "end" });
            }}
          />
        </div>
        {far ? (
          <div className="to-bottom">
            <IconButton
              icon={ArrowDown}
              className="float"
              label={t("chat.msg.toBottom")}
              onClick={() => {
                const box = scroller.current;
                if (box)
                  box.scrollTo({ top: box.scrollHeight, behavior: "smooth" });
                following.current = true;
                setFar(false);
              }}
            />
          </div>
        ) : null}
      </div>
      <div ref={foot} className="chat-foot">
        <div className="chat-col">
          {selecting !== null ? (
            <SelectPanel text={selecting} done={() => setSelecting(null)} />
          ) : null}
          <div className={`mood${moodIdle ? " idle" : ""}`} aria-live="polite">
            <BotFace
              face={(isGroup ? shown : undefined)?.face ?? bot.face}
              scale={2}
              crop
              state={mood === "idle" ? undefined : mood}
            />
            <StatusText
              mood={liveLine.driving ? "screen" : mood}
              override={statusOverride}
            />
            {liveLine.giveBack ? (
              <Button size="sm" variant="primary" onClick={liveLine.giveBack}>
                {t("threads.live.giveBack")}
              </Button>
            ) : null}
          </div>
          {state.queued ? (
            <p className="sub waiting-note">{t("chat.status.waitTurn")}</p>
          ) : null}
          {chat.error ? <p className="error">{chat.error}</p> : null}
          <QueueList
            queue={state.queue}
            botName={bot.name}
            promote={chat.promote}
            cancel={chat.cancel}
          />
          {chat.threadId !== null ? (
            <MachineBar threadId={chat.threadId} />
          ) : null}
          {!isGroup ? (
            <GoalPlanBar
              workNotes={state.workNotes}
              running={state.running || state.queued}
              onSend={(text) => send(text, "queue", [])}
              onRevise={(prefix) =>
                draft.set((prev) =>
                  prev.startsWith(prefix) ? prev : `${prefix}${prev}`,
                )
              }
            />
          ) : null}
          {!isGroup ? <VoiceBar voice={voice} /> : null}
          <BtwPanel
            btw={btw}
            errors={errors}
            onUse={(text) => ops.onQuote(text, t("chat.btw.who"))}
          />
          <Composer
            botName={bot.name}
            botId={bot.id}
            group={isGroup ? { chat: bot, members } : undefined}
            askable={isGroup ? undefined : askable}
            quote={quote}
            running={state.running || state.queued}
            text={draft.text}
            setText={draft.set}
            clearDraft={draft.clear}
            lastText={lastUserText(state.items, state.inherited)}
            voiceActive={voice.active}
            onToggleVoice={isGroup ? undefined : voice.toggle}
            onSend={(t, m, f) => send(t, m, f, voice.active)}
            onAnswer={asked ? answer : undefined}
            onStop={stopTurn}
            onAside={btw.ask}
          />
        </div>
      </div>
      {dialog}
      {project ? (
        <ChangesDrawer
          threadId={chat.threadId}
          send={(text) => void send(text, "queue")}
        />
      ) : null}
    </div>
  );
}

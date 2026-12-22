import { ArrowDown } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { t, useT } from "../../i18n";
import { api, type Bot } from "../../lib/api";
import { useFollowFlows } from "../../lib/flowBeside";
import type { Decision } from "../../lib/loopApi";
import { useMentionBots } from "../../lib/mentions";
import { go } from "../../lib/router";
import { IconButton } from "../../ui/IconButton";
import { WidgetActions } from "../../ui/markdown/widget/WidgetActions";
import { activityText, runningStep } from "./activity";
import { BtwPanel } from "./BtwPanel";
import { Composer } from "./Composer";
import { ContextChip } from "./ContextChip";
import { itemFor, lastUserText, moodOf, nowAnswering } from "./chatState";
import { EmptyState } from "./EmptyState";
import { GoalPlanBar } from "./GoalPlanBar";
import { MachineBar } from "./MachineBar";
import { Messages } from "./Messages";
import { QueueList } from "./QueueList";
import { SelectPanel } from "./SelectPanel";
import { StatusText } from "./StatusText";
import { waitingCard } from "./stepState";
import { ThreadSurfaces } from "./ThreadSurfaces";
import { useBtw } from "./useBtw";
import { useChat } from "./useChat";
import { useDraft } from "./useDraft";
import { useErrorEnv } from "./useErrorEnv";
import { useLiveLine } from "./useLiveLine";
import { useMembers } from "./useMembers";
import { useMood } from "./useMood";
import { useProviderNames } from "./useProviderNames";
import { useVoiceChat } from "./useVoiceChat";
import { VoiceBar } from "./VoiceBar";
import "./chat.css";
import "./messages.css";
import { setScheduleDraft } from "../../lib/scheduleDraft";
import { useMachines } from "../../lib/useMachines";
import { Button } from "../../ui/Button";
import { ErrorNote } from "../../ui/ErrorNote";
import { PHONE, useMedia } from "../../ui/useMedia";

/** How close to the bottom counts as "following" the newest text. */
const FOLLOW_PX = 160;
/** After the person scrolled up: how close to the bottom takes following back. */
const NEAR_PX = 8;
/** Screens above the bottom before 「到最新」 shows up. */
const FAR_SCREENS = 1;

/** Seconds the jumped-to message stays marked. */
const MARK_MS = 2500;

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
  const { members } = useMembers(bot);
  const isGroup = bot.kind === "group";
  const stopTurn = () =>
    chat.stop().then((back) => {
      // What the turn never read goes back into the box, before what is there.
      if (back.length > 0)
        draft.set((prev) => [...back, prev].filter(Boolean).join("\n"));
    });
  const voice = useVoiceChat({
    threadId: chat.threadId,
    running: chat.state.running || chat.state.queued,
    onSend: (text, mode) => void chat.send(text, mode, [], true),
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
  const following = useRef(true);
  const lastTop = useRef(0);
  // scrolled a while up: a button takes the person back to the newest
  const [far, setFar] = useState(false);
  const scroller = useRef<HTMLDivElement>(null);
  const jumped = useRef<number | null>(null);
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
    api.markRead(chat.threadId, lastSeq).catch(() => {});
  }, [settled, lastSeq, chat.threadId]);

  // Coming from a search result: load back to the message and scroll to it.
  const first = state.items[0]?.seq ?? 0;
  const { hasMore, items } = state;
  const { loadOlder } = chat;
  const top = useRef<HTMLDivElement>(null);
  const anchor = useRef<{ height: number; top: number } | null>(null);

  // Scrolled to the top: load the messages before, and keep looking at the
  // same message (the new ones grow the page above it).
  useEffect(() => {
    const el = top.current;
    const box = scroller.current;
    if (!el || !box || !hasMore || !chat.ready) return;
    const watch = new IntersectionObserver(
      (seen) => {
        if (!seen.some((e) => e.isIntersecting)) return;
        anchor.current = { height: box.scrollHeight, top: box.scrollTop };
        loadOlder();
      },
      { root: box },
    );
    watch.observe(el);
    return () => watch.disconnect();
  }, [hasMore, chat.ready, loadOlder]);
  useLayoutEffect(() => {
    const box = scroller.current;
    const was = anchor.current;
    if (!box || !was || first === 0) return;
    anchor.current = null;
    box.scrollTop = was.top + (box.scrollHeight - was.height);
  }, [first]);
  useEffect(() => {
    if (seq === undefined || !chat.ready || jumped.current === seq) return;
    if (first > seq && hasMore) {
      loadOlder();
      return;
    }
    const target = itemFor(items, seq) ?? itemFor(state.inherited, seq);
    jumped.current = seq;
    following.current = false;
    const el = target
      ? scroller.current?.querySelector<HTMLElement>(
          `[data-seq="${target.seq}"]`,
        )
      : null;
    if (!el) return;
    el.scrollIntoView({ block: "center" });
    el.classList.add("marked");
    setTimeout(() => el.classList.remove("marked"), MARK_MS);
  }, [seq, chat.ready, first, hasMore, items, state.inherited, loadOlder]);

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
      : waitingCard(state.items) === "ask"
        ? t("shell.dot.waiting")
        : waitingCard(state.items)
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
          // scrolling up, however slowly, lets go of the newest text; only the bottom takes it back
          const up = el.scrollTop < lastTop.current - 1;
          lastTop.current = el.scrollTop;
          if (up) following.current = false;
          else if (gap < (following.current ? FOLLOW_PX : NEAR_PX))
            following.current = true;
          setFar(gap > el.clientHeight * FAR_SCREENS);
        }}
      >
        <div className="chat-col">
          {state.hasMore ? (
            <div ref={top} className="older">
              {t("chat.msg.older")}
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
            <EmptyState bot={bot} send={(text) => chat.send(text, "queue")} />
          ) : null}
          <WidgetActions.Provider
            value={{ send: (text) => void chat.send(text, "queue") }}
          >
            <Messages
              items={state.items}
              members={members}
              pending={state.pending}
              queue={state.queue}
              onRetry={(id) => chat.retry(id)}
              onDiscard={chat.discard}
              ops={ops}
              unreadSeq={state.unreadSeq}
              botName={bot.name}
              botId={bot.id}
            />
            <ThreadSurfaces threadId={chat.threadId} />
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
      <div className="chat-foot">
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
              onSend={(text) => chat.send(text, "queue", [])}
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
            onSend={(t, m, f) => chat.send(t, m, f, voice.active)}
            onStop={stopTurn}
            onAside={btw.ask}
          />
        </div>
      </div>
    </div>
  );
}

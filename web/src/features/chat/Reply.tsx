import { ChevronDown, ChevronRight } from "lucide-react";
import { t, useT } from "../../i18n";
import type { Bot, BotItem } from "../../lib/api";
import type { MarginNote, MemoryUse } from "../../lib/chatTypes";
import { codedText } from "../../lib/codedText";
import { Disclosure } from "../../ui/Disclosure";
import { Markdown } from "../../ui/markdown/Markdown";
import { RowButton } from "../../ui/RowButton";
import { SendChips } from "../../ui/SendChips";
import { AnsweredLine } from "./AnsweredLine";
import { AskedLine } from "./AskedLine";
import { stepsDid, stepsSummary } from "./activity";
import { ErrorCard, type ErrorEnv } from "./ErrorCard";
import { FileCards } from "./FileCards";
import { GoalVerdictLine } from "./GoalVerdictLine";
import { ResumeCard, TurnCard } from "./LoopCards";
import { MarginNotes } from "./MarginNotes";
import { McpAppCards } from "./McpAppCards";
import { MemoryUsed } from "./MemoryUsed";
import { Speaker } from "./MessageParts";
import type { MessageOps } from "./messageOps";
import { ReactionPills } from "./Reactions";
import { RuleProposeStep } from "./RuleProposeStep";
import { ScheduleSteps } from "./ScheduleStep";
import { Steps } from "./Steps";
import { SummaryBox } from "./SummaryBox";
import { turnParts } from "./turnParts";
import { VersionSwitch } from "./VersionSwitch";
import { Waiting } from "./Waiting";

/** A reply: the version being looked at, and what can be done under it. */
export type ReactProps = Omit<Parameters<typeof ReactionPills>[0], "emojis">;

export function Reply(props: {
  item: BotItem;
  shown: BotItem;
  all: number;
  at: number;
  who?: Bot;
  /** Set when this is the last thing in the chat and may be written again. */
  again?: () => void;
  fallback?: () => void;
  /** Says one of the things the Bot offered to do next; set like `again`, so an older answer offers none. */
  onNext?: (text: string) => void;
  errors?: ErrorEnv;
  pick: (n: number) => void;
  reacts?: ReactProps;
  /** The steps are opened (from the ⋯ menu). */
  steps?: boolean;
  /** Fold or unfold the steps. */
  onSteps?: () => void;
  /** This is the last thing in the chat: an interrupted turn then offers 「繼續」. */
  latest?: boolean;
  /** Answers to the cards; absent in read-only history. */
  ops?: Pick<MessageOps, "onDecide" | "onResume">;
  /** The thread, so an opened step can show its prompt. */
  threadId?: number | null;
  /** The chat's Bot, named on its approval card. */
  botName?: string;
  /** The chat's Bot, whose work folder the edited files are in (a group's speaker wins). */
  botId?: number;
  /** What the background tidying wrote after this answer: folded next to the steps. */
  margin?: MarginNote[];
  /** Notices said during this answer: they sit in 「看過程」 too. */
  notices?: string[];
  /** The memory the message used: in 「看過程」. */
  memory?: MemoryUse[];
  /** Summaries of earlier talk made right after this answer: in 「看過程」 too. */
  summaries?: { text: string; seq: number }[];
}) {
  useT();
  const { item, shown, again, ops } = props;
  const stopped =
    shown.status === "stopped" ||
    (shown.interrupted && shown.status !== "interrupted");
  const card = shown.card;
  const parts = turnParts(shown);
  // notes fold with the steps; only a proposed rule waits for a yes, under the answer
  const margin = (props.margin ?? []).filter((n) => !asksYou(n));
  const asks = (props.margin ?? []).filter(asksYou);
  const notices = [...shown.notes, ...(props.notices ?? [])];
  const memory = props.memory ?? [];
  const summaries = props.summaries ?? [];
  // everything about how the answer came about folds into one 「看過程」
  const hasProcess =
    parts.trail.length > 0 ||
    margin.length > 0 ||
    notices.length > 0 ||
    memory.length > 0 ||
    summaries.length > 0 ||
    !!shown.original;
  const open = !!props.steps;
  const did = stepsDid(shown.steps ?? []);
  return (
    <div className="reply">
      {props.who ? <Speaker who={props.who} /> : null}
      {hasProcess ? (
        <div className="turn-folds">
          <Fold open={open} onClick={props.onSteps}>
            {shown.status === "running" && parts.trail.length
              ? stepsSummary(shown.steps ?? [], parts.said)
              : t("chat.stepsLine.view")}
            {shown.status !== "running" && did ? (
              <span className="steps-what">{did}</span>
            ) : null}
          </Fold>
        </div>
      ) : null}
      {open ? (
        <div className="process">
          {notices.map((n) => (
            <p key={n} className="note">
              {codedText(n)}
            </p>
          ))}
          {memory.length ? <MemoryUsed items={memory} /> : null}
          {parts.trail.length ? (
            <Steps parts={parts.trail} threadId={props.threadId} />
          ) : null}
          {margin.length ? <MarginNotes items={margin} bare /> : null}
          {summaries.map((s) => (
            <SummaryBox key={s.seq} text={s.text} seq={s.seq} />
          ))}
          {shown.original ? (
            <Disclosure title={t("chat.msg.original")}>
              <p className="reply-original">{shown.original}</p>
            </Disclosure>
          ) : null}
        </div>
      ) : null}
      <AnsweredLine steps={shown.steps} />
      {shown.status === "running" &&
      !parts.live &&
      !parts.answer &&
      !card &&
      parts.trail.length === 0 ? (
        <Waiting since={shown.at_ms} />
      ) : null}
      {parts.live ? (
        <div className="reply-live" data-live>
          <Markdown text={parts.live} streaming />
        </div>
      ) : null}
      {parts.answer ? (
        <div className="text">
          <Markdown
            reading
            text={parts.answer}
            streaming={shown.status === "running"}
          />
        </div>
      ) : null}
      {props.onNext && shown === item && parts.next.length ? (
        <SendChips
          key={shown.turn_id}
          label={t("chat.msg.next")}
          items={parts.next}
          send={props.onNext}
        />
      ) : null}
      <McpAppCards steps={shown.steps} threadId={props.threadId} />
      <FileCards
        steps={shown.steps}
        botId={shown.speaker ?? props.botId}
        threadId={props.threadId ?? undefined}
      />
      {asks.length ? <MarginNotes items={asks} bare /> : null}
      {shown.steps?.map((s) =>
        s.detail?.kind === "rule_propose" ? (
          <RuleProposeStep
            key={s.id}
            ruleId={s.detail.rule_id}
            why={s.detail.why}
          />
        ) : null,
      )}
      <ScheduleSteps steps={shown.steps} threadId={props.threadId} />
      <AskedLine steps={shown.steps} />
      <GoalVerdictLine verdict={shown.verdict} />
      {ops && card ? (
        <TurnCard
          card={card}
          turnId={shown.turn_id}
          threadId={props.threadId}
          botName={props.who?.name ?? props.botName ?? ""}
          onDecide={ops.onDecide}
        />
      ) : null}
      {shown.status === "interrupted" && props.latest ? (
        <ResumeCard
          tools={shown.resume ?? []}
          onResume={shown === item ? ops?.onResume : undefined}
        />
      ) : null}
      {shown.status === "failed" && shown.error ? (
        <ErrorCard
          item={shown}
          env={props.errors}
          again={shown === item ? again : undefined}
          useFallback={shown === item ? props.fallback : undefined}
        />
      ) : null}
      {props.reacts ? (
        <ReactionPills emojis={shown.reactions} {...props.reacts} />
      ) : null}
      {shown.status !== "running" &&
      (props.all > 1 ||
        stopped ||
        (shown.status === "interrupted" && !props.latest)) ? (
        <p className="meta">
          {props.all > 1 ? (
            <VersionSwitch at={props.at} total={props.all} pick={props.pick} />
          ) : null}
          {stopped ? t("chat.msg.stopped") : ""}
          {shown.status === "interrupted" && !props.latest
            ? t("chat.msg.interrupted")
            : ""}
        </p>
      ) : null}
    </div>
  );
}

const asksYou = (n: MarginNote) => n.action === "rule";

/** One folded line above the answer (the steps, what was noted): all of them sit in one row. */
function Fold(props: {
  open: boolean;
  onClick?: () => void;
  children: React.ReactNode;
}) {
  return (
    <RowButton
      className="steps-line"
      aria-expanded={props.open}
      onClick={props.onClick}
    >
      {props.open ? (
        <ChevronDown size={14} aria-hidden="true" />
      ) : (
        <ChevronRight size={14} aria-hidden="true" />
      )}
      {props.children}
    </RowButton>
  );
}

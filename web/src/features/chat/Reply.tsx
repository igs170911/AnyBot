import { ChevronDown, ChevronRight } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../i18n";
import type { Bot, BotItem } from "../../lib/api";
import type { MarginNote } from "../../lib/chatTypes";
import { codedText } from "../../lib/codedText";
import { Disclosure } from "../../ui/Disclosure";
import { Markdown } from "../../ui/markdown/Markdown";
import { RowButton } from "../../ui/RowButton";
import { AskedLine } from "./AskedLine";
import { stepsSummary } from "./activity";
import { ErrorCard, type ErrorEnv } from "./ErrorCard";
import { FileCards } from "./FileCards";
import { ResumeCard, TurnCard } from "./LoopCards";
import { MarginNotes } from "./MarginNotes";
import { Speaker } from "./MessageParts";
import type { MessageOps } from "./messageOps";
import { ReactionPills } from "./Reactions";
import { RuleProposeStep } from "./RuleProposeStep";
import { ScheduleSteps } from "./ScheduleStep";
import { Steps } from "./Steps";
import { turnParts } from "./turnParts";
import { VersionSwitch } from "./VersionSwitch";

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
  /** What the background tidying wrote after this answer: folded next to the steps. */
  margin?: MarginNote[];
}) {
  useT();
  const { item, shown, again, ops } = props;
  const stopped =
    shown.status === "stopped" ||
    (shown.interrupted && shown.status !== "interrupted");
  const card = shown.card;
  const parts = turnParts(shown);
  // notes fold with the steps; a learned skill or a proposed rule waits for a yes, under the answer
  const margin = (props.margin ?? []).filter((n) => !asksYou(n));
  const asks = (props.margin ?? []).filter(asksYou);
  const [notesOpen, setNotesOpen] = useState(false);
  return (
    <div className="reply">
      {props.who ? <Speaker who={props.who} /> : null}
      {shown.notes.map((n) => (
        <p key={n} className="note">
          {codedText(n)}
        </p>
      ))}
      {parts.trail.length || margin.length ? (
        <div className="turn-folds">
          {parts.trail.length ? (
            <Fold open={!!props.steps} onClick={props.onSteps}>
              {stepsSummary(shown.steps ?? [], parts.said)}
            </Fold>
          ) : null}
          {margin.length ? (
            <Fold open={notesOpen} onClick={() => setNotesOpen(!notesOpen)}>
              {t("memory.margin.sum", { n: margin.length })}
            </Fold>
          ) : null}
        </div>
      ) : null}
      {props.steps && parts.trail.length ? (
        <Steps parts={parts.trail} threadId={props.threadId} />
      ) : null}
      {notesOpen && margin.length ? <MarginNotes items={margin} bare /> : null}
      {parts.answer ? (
        <div className="text">
          <Markdown
            text={parts.answer}
            streaming={shown.status === "running"}
          />
        </div>
      ) : null}
      {shown.original ? (
        <Disclosure title={t("chat.msg.original")}>
          <p className="reply-original">{shown.original}</p>
        </Disclosure>
      ) : null}
      <FileCards steps={shown.steps} />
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

const asksYou = (n: MarginNote) => n.action === "rule" || n.action === "skill";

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

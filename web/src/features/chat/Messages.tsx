import { Fragment } from "react";
import { t, useT } from "../../i18n";
import type { Bot, ChatItem, QueuedMessage } from "../../lib/api";
import type { MarginNote } from "../../lib/chatTypes";
import { codedText, codeOf } from "../../lib/codedText";
import { RowButton } from "../../ui/RowButton";
import { BotRow } from "./BotRow";
import {
  type PendingMessage,
  pendingStatus,
  queuedStatus,
  speakerTags,
} from "./chatState";
import { MarginNotes } from "./MarginNotes";
import { Files } from "./MessageParts";
import type { MessageOps } from "./messageOps";
import { BubbleText } from "./ReplyQuote";
import { SummaryBox } from "./SummaryBox";
import { dateLabel, needsStamp } from "./time";
import { UserRow } from "./UserRow";

/** A line of the chat itself rather than a message or answer. */
const aside = (i: ChatItem | undefined) =>
  i?.kind === "notice" || i?.kind === "summary" || i?.kind === "margin";

/** Time of the message or answer before `at` (lines of the chat itself do not count). */
function stampBefore(items: ChatItem[], at: number): number | null {
  for (let n = at - 1; n >= 0; n--) {
    const i = items[n];
    if (i && !aside(i)) return i.at_ms;
  }
  return null;
}

/**
 * Position of the last message or answer. Lines of the chat itself do not count, nor what was
 * said while a turn worked: that turn read it, so its answer is still the last one.
 */
function lastReal(items: ChatItem[]): number {
  for (let n = items.length - 1; n >= 0; n--) {
    const i = items[n];
    if (!aside(i) && !(i.kind === "user" && i.interjected)) return n;
  }
  return -1;
}

/** Notices the person has to act on, or did themself after the answer: they stay in the chat, not in 「看過程」. */
const ACT = new Set([
  "agent_sandbox_blocked",
  "agent_acted_unasked",
  "agent_acted_unasked_what",
  "agent_step_blocked",
  "project_rewound",
  "project_rewind_undone",
]);

/** Whether the notice at `at` says of the last answer, still failed, when it is tried again. */
function triesAgain(items: ChatItem[], at: number): boolean {
  const says = (i: ChatItem) =>
    i.kind === "notice" && codeOf(i.text) === "follow_retry";
  const i = items[at];
  const last = items[lastReal(items)];
  return (
    !!i &&
    says(i) &&
    !items.slice(at + 1).some((n) => says(n) || !aside(n)) &&
    last?.kind === "bot" &&
    last.status === "failed"
  );
}

/** A notice, what the tidying wrote or a summary of earlier talk: it folds into the answer it follows. */
function foldable(items: ChatItem[], at: number): boolean {
  const i = items[at];
  return (
    i?.kind === "margin" ||
    i?.kind === "summary" ||
    (i?.kind === "notice" &&
      !ACT.has(codeOf(i.text) ?? "") &&
      !triesAgain(items, at))
  );
}

/** Whether the line at `at` follows an answer and so sits in its 「看過程」. */
function folded(items: ChatItem[], at: number): boolean {
  let n = at - 1;
  while (n >= 0 && foldable(items, n)) n--;
  return items[n]?.kind === "bot";
}

/** Whether the next message or answer after `at` is an answer. */
function answered(items: ChatItem[], at: number): boolean {
  let n = at + 1;
  while (n < items.length && aside(items[n])) n++;
  return items[n]?.kind === "bot";
}

/** The notices and notes right after the answer at `at`, and the memory its message used. */
function around(items: ChatItem[], at: number) {
  const notices: string[] = [];
  const margin: MarginNote[] = [];
  const summaries: { text: string; seq: number }[] = [];
  for (let n = at + 1; foldable(items, n); n++) {
    const i = items[n];
    if (i?.kind === "notice") notices.push(i.text);
    if (i?.kind === "margin") margin.push(...i.items);
    if (i?.kind === "summary") summaries.push({ text: i.text, seq: i.seq });
  }
  let u = at - 1;
  while (u >= 0 && aside(items[u])) u--;
  const asked = items[u];
  const memory = asked?.kind === "user" ? asked.memory : undefined;
  return { notices, margin, memory, summaries };
}

export function Messages(props: {
  items: ChatItem[];
  pending: PendingMessage[];
  /** Messages waiting for the running turn to end: faint bubbles at the end. */
  queue?: QueuedMessage[];
  onRetry: (clientId: string) => void;
  /** 「刪除」 on a message that did not go out. */
  onDiscard?: (clientId: string) => void;
  /** Absent for history that cannot be acted on (the part a fork inherited). */
  ops?: MessageOps;
  /** The members of a group chat, to label who answered. */
  members?: Bot[];
  /** The answer the 「以下為未讀」 line goes above. */
  unreadSeq?: number | null;
  /** The chat's Bot, named on its approval card. */
  botName?: string;
  /** The chat's Bot, for the files its edits made. */
  botId?: number;
}) {
  useT();
  const { items, pending, queue = [], onRetry, ops, members = [] } = props;
  const { onDiscard } = props;
  const tags = speakerTags(items);
  const last = lastReal(items);
  return (
    <>
      {items.map((i, at) => {
        const before = stampBefore(items, at);
        return (
          <Fragment key={`${i.kind}${i.kind === "bot" ? i.turn_id : i.seq}`}>
            {!aside(i) && needsStamp(before, i.at_ms) ? (
              <p className="stamp" data-seq={`stamp${i.seq}`}>
                {dateLabel(i.at_ms)}
              </p>
            ) : null}
            {i.kind === "bot" && i.seq === props.unreadSeq ? (
              <p className="unread-line" data-unread>
                {t("chat.msg.unread")}
              </p>
            ) : null}
            {foldable(items, at) && folded(items, at) ? null : i.kind ===
              "notice" ? (
              <p className="notice" data-seq={i.seq}>
                {codedText(i.text)}
              </p>
            ) : i.kind === "margin" ? (
              <MarginNotes items={i.items} />
            ) : i.kind === "summary" ? (
              <SummaryBox text={i.text} seq={i.seq} />
            ) : i.kind === "user" ? (
              <UserRow
                text={i.text}
                files={i.attachments}
                // the answer shows it in its 「看過程」; a message nobody answered keeps it
                memory={answered(items, at) ? undefined : i.memory}
                askedBy={i.asked_by}
                botReactions={i.bot_reactions}
                interjected={i.interjected}
                seq={i.seq}
                ops={ops}
                noReply={at === last && !!ops?.idle && pending.length === 0}
              />
            ) : (
              <BotRow
                item={i}
                ops={ops}
                last={at === last}
                botName={props.botName}
                botId={props.botId}
                {...around(items, at)}
                who={
                  tags[at] ? members.find((m) => m.id === i.speaker) : undefined
                }
              />
            )}
          </Fragment>
        );
      })}
      {queue.map((q) => (
        <div key={`q${q.seq}`} className="msg-pending" data-queued={q.seq}>
          <div className="bubble pending">
            <BubbleText text={q.text} />
            <Files files={q.attachments} />
          </div>
          <p className="bubble-state">{queuedStatus(q)}</p>
        </div>
      ))}
      {pending.map((p) => (
        <div key={`p${p.clientId}`} className="msg-pending">
          <div className={p.failed ? "bubble failed" : "bubble pending"}>
            <BubbleText text={p.text} />
            <Files files={p.files} />
            {p.failed ? (
              <>
                <RowButton
                  className="retry"
                  onClick={() => onRetry(p.clientId)}
                >
                  {t("chat.msg.retry")}
                </RowButton>
                {onDiscard ? (
                  <RowButton
                    className="retry"
                    onClick={() => onDiscard(p.clientId)}
                  >
                    {t("chat.msg.discard")}
                  </RowButton>
                ) : null}
              </>
            ) : null}
          </div>
          <p className="bubble-state">{pendingStatus(p)}</p>
        </div>
      ))}
    </>
  );
}

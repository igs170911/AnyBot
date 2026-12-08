import { Fragment } from "react";
import { t, useT } from "../../i18n";
import type { Bot, ChatItem, QueuedMessage } from "../../lib/api";
import { codedText } from "../../lib/codedText";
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

/** Position of the last message or answer (lines of the chat itself do not count). */
function lastReal(items: ChatItem[]): number {
  for (let n = items.length - 1; n >= 0; n--) if (!aside(items[n])) return n;
  return -1;
}

/** What the tidying wrote right after the answer at `at`, if it did. */
function marginAfter(items: ChatItem[], at: number) {
  const n = items[at + 1];
  return n?.kind === "margin" ? n.items : undefined;
}

export function Messages(props: {
  items: ChatItem[];
  pending: PendingMessage[];
  /** Messages waiting for the running turn to end: faint bubbles at the end. */
  queue?: QueuedMessage[];
  onRetry: (clientId: string) => void;
  /** Absent for history that cannot be acted on (the part a fork inherited). */
  ops?: MessageOps;
  /** The members of a group chat, to label who answered. */
  members?: Bot[];
  /** The answer the 「以下為未讀」 line goes above. */
  unreadSeq?: number | null;
  /** The chat's Bot, named on its approval card. */
  botName?: string;
}) {
  useT();
  const { items, pending, queue = [], onRetry, ops, members = [] } = props;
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
            {i.kind === "notice" ? (
              <p className="notice" data-seq={i.seq}>
                {codedText(i.text)}
              </p>
            ) : i.kind === "margin" ? (
              // right after an answer it folds next to that answer's steps
              items[at - 1]?.kind === "bot" ? null : (
                <MarginNotes items={i.items} />
              )
            ) : i.kind === "summary" ? (
              <SummaryBox text={i.text} seq={i.seq} />
            ) : i.kind === "user" ? (
              <UserRow
                text={i.text}
                files={i.attachments}
                memory={i.memory}
                askedBy={i.asked_by}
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
                margin={marginAfter(items, at)}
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
              <RowButton className="retry" onClick={() => onRetry(p.clientId)}>
                {t("chat.msg.retry")}
              </RowButton>
            ) : null}
          </div>
          <p className="bubble-state">{pendingStatus(p)}</p>
        </div>
      ))}
    </>
  );
}

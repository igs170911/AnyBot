import { ChevronDown, ChevronRight, ListChecks, RefreshCw } from "lucide-react";
import { Fragment, type ReactNode, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { t, useT } from "../../i18n";
import type {
  AttachmentInfo,
  Bot,
  BotItem,
  ChatItem,
  QueuedMessage,
} from "../../lib/api";
import { codedText } from "../../lib/codedText";
import { Linkify } from "../../ui/markdown/Linkify";
import { Markdown } from "../../ui/markdown/Markdown";
import { FileCard } from "./Attachments";
import { stepsSummary } from "./activity";
import {
  metaLine,
  type PendingMessage,
  pendingStatus,
  queuedStatus,
  speakerTags,
} from "./chatState";
import { ErrorCard, type ErrorEnv } from "./ErrorCard";
import { FileCards } from "./FileCards";
import { ResumeCard, TurnCard } from "./LoopCards";
import { type MenuItem, MessageMenu, useLongPress } from "./MessageMenu";
import {
  copyItem,
  forkItem,
  type MessageOps,
  plainItem,
  quoteItem,
  selectItem,
} from "./messageOps";
import { ReactionPills } from "./Reactions";
import { ReplyActions } from "./ReplyActions";
import { BubbleText } from "./ReplyQuote";
import { Steps } from "./Steps";
import { SummaryBox } from "./SummaryBox";
import { stepsLabel } from "./steps";
import { dateLabel, needsStamp } from "./time";
import { VersionSwitch } from "./VersionSwitch";

/** The row of a message: its ⋯ menu, which a long press also opens. */
function Row(props: {
  className: string;
  seq: number;
  items: MenuItem[] | null;
  children: ReactNode;
  menuFirst?: boolean;
}) {
  useT();
  const [open, setOpen] = useState(false);
  const press = useLongPress(() => setOpen(true));
  const menu = props.items ? (
    <MessageMenu items={props.items} open={open} setOpen={setOpen} />
  ) : null;
  return (
    <div className={props.className} data-seq={props.seq} {...press}>
      {props.menuFirst ? menu : null}
      {props.children}
      {props.menuFirst ? null : menu}
    </div>
  );
}

/** The files that went with a message, under its words. */
function Files({ files }: { files?: AttachmentInfo[] }) {
  if (!files || files.length === 0) return null;
  return (
    <div className="att-list">
      {files.map((f) => (
        <FileCard key={f.id} file={f} />
      ))}
    </div>
  );
}

function Speaker({ who }: { who: Bot }) {
  return (
    <p className="speaker">
      <BotFace face={who.face} scale={2} />
      <b>{who.name}</b>
    </p>
  );
}

/** A reply: the version being looked at, and what can be done under it. */
type ReactProps = Omit<Parameters<typeof ReactionPills>[0], "emojis">;

function Reply(props: {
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
  /** The chat's Bot, named on its approval card. */
  botName?: string;
}) {
  useT();
  const { item, shown, again, ops } = props;
  const stopped =
    shown.status === "stopped" ||
    (shown.interrupted && shown.status !== "interrupted");
  const card = shown.card;
  return (
    <div className="reply">
      {props.who ? <Speaker who={props.who} /> : null}
      {shown.notes.map((n) => (
        <p key={n} className="note">
          {codedText(n)}
        </p>
      ))}
      {shown.steps?.length ? (
        <button
          type="button"
          className="steps-line"
          aria-expanded={!!props.steps}
          onClick={props.onSteps}
        >
          {props.steps ? (
            <ChevronDown size={14} aria-hidden="true" />
          ) : (
            <ChevronRight size={14} aria-hidden="true" />
          )}
          {stepsSummary(shown.steps)}
        </button>
      ) : null}
      {props.steps && shown.steps?.length ? (
        <Steps steps={shown.steps} />
      ) : null}
      {shown.text ? (
        <div className="text">
          <Markdown text={shown.text} streaming={shown.status === "running"} />
        </div>
      ) : null}
      <FileCards steps={shown.steps} />
      {ops && card ? (
        <TurnCard
          card={card}
          turnId={shown.turn_id}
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

function BotRow(props: {
  item: BotItem;
  who?: Bot;
  ops?: MessageOps;
  last: boolean;
  botName?: string;
}) {
  useT();
  const { item, ops, last } = props;
  const [picked, setPicked] = useState<number | null>(null);
  const [menu, setMenu] = useState(false);
  const [stepsOpen, setStepsOpen] = useState(false);
  // which picker is open: the one by the hover buttons, or the one by the pills
  const [picker, setPicker] = useState<"hov" | "pills" | null>(null);
  const press = useLongPress(() => setMenu(true));
  const all = [...item.versions, item];
  const at = Math.min(picked ?? all.length - 1, all.length - 1);
  const shown = all[at] ?? item;
  const can = !!ops && last && ops.idle && item.status !== "running";
  const settled = !!ops && item.status !== "running";
  const menuItems: MenuItem[] = [];
  if (ops && settled) {
    if (shown.text)
      menuItems.push(
        copyItem(shown.text),
        selectItem(ops, shown.text),
        quoteItem(ops, shown.text, props.who?.name),
        plainItem(shown.text),
      );
    if (can)
      menuItems.push({
        key: "again",
        label: t("chat.msg.regenerate"),
        icon: <RefreshCw size={14} />,
        run: ops.onRegenerate,
      });
    const n = shown.steps?.length ?? 0;
    if (n > 0)
      menuItems.push({
        key: "steps",
        label: stepsLabel(n, stepsOpen),
        icon: <ListChecks size={14} />,
        run: () => setStepsOpen(!stepsOpen),
      });
    menuItems.push(forkItem(ops, item.end_seq));
  }
  const react = (emoji: string, on: boolean) =>
    ops?.onReact(shown.seq, emoji, on);
  const info = [ops?.service(shown.provider_id ?? null), metaLine(shown)]
    .filter(Boolean)
    .join(" · ");
  return (
    <div
      className={menu || picker ? "msg-row busy" : "msg-row"}
      data-seq={item.seq}
      {...press}
    >
      <Reply
        item={item}
        shown={shown}
        all={all.length}
        at={at}
        who={props.who}
        botName={props.botName}
        again={can ? ops.onRegenerate : undefined}
        fallback={can ? ops.onFallback : undefined}
        errors={ops?.errors}
        steps={stepsOpen}
        onSteps={() => setStepsOpen(!stepsOpen)}
        latest={last}
        ops={ops && last ? ops : undefined}
        pick={setPicked}
        reacts={
          ops && settled
            ? {
                onRemove: (e) => react(e, false),
                picking: picker === "pills",
                setPicking: (o) => {
                  setMenu(false);
                  setPicker(o ? "pills" : null);
                },
                onPick: (e) => react(e, !shown.reactions.includes(e)),
              }
            : undefined
        }
      />
      {ops && settled && menuItems.length > 0 ? (
        <ReplyActions
          items={menuItems}
          info={info}
          at={shown.at_ms}
          mine={shown.reactions}
          menu={menu}
          setMenu={setMenu}
          picker={picker === "hov"}
          setPicker={(o) => setPicker(o ? "hov" : null)}
          onQuote={
            shown.text
              ? () => ops.onQuote(shown.text, props.who?.name)
              : undefined
          }
          onReact={(e) => react(e, !shown.reactions.includes(e))}
        />
      ) : null}
    </div>
  );
}

function UserRow(props: {
  text: string;
  files?: AttachmentInfo[];
  seq: number;
  ops?: MessageOps;
  noReply: boolean;
}) {
  useT();
  const { ops, text, seq } = props;
  const items = ops
    ? [
        copyItem(text),
        selectItem(ops, text),
        quoteItem(ops, text, t("chat.msg.you")),
        forkItem(ops, seq),
      ]
    : null;
  return (
    <>
      <Row className="msg-row user" seq={seq} items={items} menuFirst>
        <div className="bubble">
          {text ? (
            <BubbleText text={text} render={(t) => <Linkify text={t} />} />
          ) : null}
          <Files files={props.files} />
        </div>
      </Row>
      {ops && props.noReply ? (
        <p className="noreply">
          {t("chat.msg.noReply")}
          <button type="button" onClick={ops.onResend}>
            <RefreshCw size={13} />
            {t("chat.msg.resend")}
          </button>
        </p>
      ) : null}
    </>
  );
}

/** A line of the chat itself rather than a message or answer. */
const aside = (i: ChatItem | undefined) =>
  i?.kind === "notice" || i?.kind === "summary";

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
            ) : i.kind === "summary" ? (
              <SummaryBox text={i.text} seq={i.seq} />
            ) : i.kind === "user" ? (
              <UserRow
                text={i.text}
                files={i.attachments}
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
              <button
                type="button"
                className="retry"
                onClick={() => onRetry(p.clientId)}
              >
                {t("chat.msg.retry")}
              </button>
            ) : null}
          </div>
          <p className="bubble-state">{pendingStatus(p)}</p>
        </div>
      ))}
    </>
  );
}

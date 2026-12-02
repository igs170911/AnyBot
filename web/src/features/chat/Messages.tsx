import { Copy, GitBranch, Quote, RefreshCw } from "lucide-react";
import { type ReactNode, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import type {
  AttachmentInfo,
  Bot,
  BotItem,
  ChatItem,
  QueuedMessage,
} from "../../lib/api";
import { copyText } from "../../lib/clipboard";
import { plainLines } from "../../lib/plainText";
import { CopyButton } from "../../ui/markdown/CopyButton";
import { Linkify } from "../../ui/markdown/Linkify";
import { Markdown } from "../../ui/markdown/Markdown";
import { FileCard } from "./Attachments";
import {
  metaLine,
  type PendingMessage,
  pendingStatus,
  queuedStatus,
  speakerTags,
} from "./chatState";
import { type MenuItem, MessageMenu, useLongPress } from "./MessageMenu";
import { VersionSwitch } from "./VersionSwitch";

/** What can be done with a message; the chat gives these to its own messages only. */
export type MessageOps = {
  /** Nothing is running or waiting, so an answer may be written again. */
  idle: boolean;
  /** A group chat: its rounds are not regenerated. */
  group: boolean;
  onFork: (seq: number) => void;
  onQuote: (text: string) => void;
  onRegenerate: () => void;
  onResend: () => void;
};

function copyItem(text: string): MenuItem {
  return {
    key: "copy",
    label: "複製",
    icon: <Copy size={14} />,
    run: () => void copyText(text),
  };
}

function quoteItem(ops: MessageOps, text: string): MenuItem {
  return {
    key: "quote",
    label: "引用回覆",
    icon: <Quote size={14} />,
    run: () => ops.onQuote(text),
  };
}

function forkItem(ops: MessageOps, seq: number): MenuItem {
  return {
    key: "fork",
    label: "從這裡開新對話",
    icon: <GitBranch size={14} />,
    run: () => ops.onFork(seq),
  };
}

/** The row of a message: its ⋯ menu, which a long press also opens. */
function Row(props: {
  className: string;
  seq: number;
  items: MenuItem[] | null;
  children: ReactNode;
  menuFirst?: boolean;
}) {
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
function Reply(props: {
  item: BotItem;
  who?: Bot;
  /** Set when this is the last thing in the chat and may be written again. */
  again?: () => void;
  picked: number | null;
  pick: (n: number) => void;
}) {
  const { item, again, picked, pick } = props;
  const all = [...item.versions, item];
  const at = Math.min(picked ?? all.length - 1, all.length - 1);
  const shown = all[at] ?? item;
  const meta = metaLine(shown);
  return (
    <div className="reply">
      {props.who ? <Speaker who={props.who} /> : null}
      {shown.notes.map((n) => (
        <p key={n} className="note">
          {n}
        </p>
      ))}
      {shown.text ? (
        <div className="text">
          <Markdown text={shown.text} streaming={shown.status === "running"} />
        </div>
      ) : null}
      {shown.status === "failed" && shown.error ? (
        <p className="error">
          {shown.error.message}
          {again && shown === item ? (
            <button type="button" className="retry-reply" onClick={again}>
              <RefreshCw size={13} />
              重試
            </button>
          ) : null}
        </p>
      ) : null}
      {shown.status !== "running" ? (
        <p className="meta">
          {all.length > 1 ? (
            <VersionSwitch at={at} total={all.length} pick={pick} />
          ) : null}
          {shown.status === "stopped" || shown.interrupted ? "已停止 · " : ""}
          {meta}
          {shown.text ? (
            <span className="reply-actions">
              <CopyButton getText={() => shown.text} className="reply-copy" />
              <CopyButton
                getText={() => plainLines(shown.text)}
                className="reply-copy"
                label="複製成純文字"
              />
            </span>
          ) : null}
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
}) {
  const { item, ops, last } = props;
  const [picked, setPicked] = useState<number | null>(null);
  const all = [...item.versions, item];
  const shown = all[Math.min(picked ?? all.length - 1, all.length - 1)] ?? item;
  const can =
    !!ops && last && ops.idle && !ops.group && item.status !== "running";
  const menu: MenuItem[] = [];
  if (ops && item.status !== "running") {
    if (shown.text) menu.push(copyItem(shown.text), quoteItem(ops, shown.text));
    if (can)
      menu.push({
        key: "again",
        label: "重新產生",
        icon: <RefreshCw size={14} />,
        run: ops.onRegenerate,
      });
    menu.push(forkItem(ops, item.end_seq));
  }
  return (
    <Row
      className="msg-row"
      seq={item.seq}
      items={ops && menu.length > 0 ? menu : null}
    >
      <Reply
        item={item}
        who={props.who}
        again={can ? ops.onRegenerate : undefined}
        picked={picked}
        pick={setPicked}
      />
    </Row>
  );
}

function UserRow(props: {
  text: string;
  files?: AttachmentInfo[];
  seq: number;
  ops?: MessageOps;
  noReply: boolean;
}) {
  const { ops, text, seq } = props;
  const items = ops
    ? [copyItem(text), quoteItem(ops, text), forkItem(ops, seq)]
    : null;
  return (
    <>
      <Row className="msg-row user" seq={seq} items={items} menuFirst>
        <div className="bubble">
          {text ? <Linkify text={text} /> : null}
          <Files files={props.files} />
        </div>
      </Row>
      {ops && props.noReply ? (
        <p className="noreply">
          還沒有回覆
          <button type="button" onClick={ops.onResend}>
            <RefreshCw size={13} />
            重新傳送
          </button>
        </p>
      ) : null}
    </>
  );
}

/** Position of the last message or answer (lines of the chat itself do not count). */
function lastReal(items: ChatItem[]): number {
  for (let n = items.length - 1; n >= 0; n--)
    if (items[n]?.kind !== "notice") return n;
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
}) {
  const { items, pending, queue = [], onRetry, ops, members = [] } = props;
  const tags = speakerTags(items);
  const last = lastReal(items);
  return (
    <>
      {items.map((i, at) =>
        i.kind === "notice" ? (
          <p key={`n${i.seq}`} className="notice" data-seq={i.seq}>
            {i.text}
          </p>
        ) : i.kind === "user" ? (
          <UserRow
            key={`u${i.seq}`}
            text={i.text}
            files={i.attachments}
            seq={i.seq}
            ops={ops}
            noReply={at === last && !!ops?.idle && pending.length === 0}
          />
        ) : (
          <BotRow
            key={`b${i.turn_id}`}
            item={i}
            ops={ops}
            last={at === last}
            who={tags[at] ? members.find((m) => m.id === i.speaker) : undefined}
          />
        ),
      )}
      {queue.map((q) => (
        <div key={`q${q.seq}`} className="msg-pending" data-queued={q.seq}>
          <div className="bubble pending">
            {q.text}
            <Files files={q.attachments} />
          </div>
          <p className="bubble-state">{queuedStatus(q)}</p>
        </div>
      ))}
      {pending.map((p) => (
        <div key={`p${p.clientId}`} className="msg-pending">
          <div className={p.failed ? "bubble failed" : "bubble pending"}>
            {p.text}
            <Files files={p.files} />
            {p.failed ? (
              <button
                type="button"
                className="retry"
                onClick={() => onRetry(p.clientId)}
              >
                重送
              </button>
            ) : null}
          </div>
          <p className="bubble-state">{pendingStatus(p)}</p>
        </div>
      ))}
    </>
  );
}

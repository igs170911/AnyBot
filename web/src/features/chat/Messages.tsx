import { GitBranch, MoreHorizontal } from "lucide-react";
import { useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import type {
  AttachmentInfo,
  Bot,
  ChatItem,
  QueuedMessage,
} from "../../lib/api";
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

type BotItem = Extract<ChatItem, { kind: "bot" }>;

function Reply({ item, who }: { item: BotItem; who?: Bot }) {
  const meta = metaLine(item);
  return (
    <div className="reply">
      {who ? <Speaker who={who} /> : null}
      {item.notes.map((n) => (
        <p key={n} className="note">
          {n}
        </p>
      ))}
      {item.text ? (
        <div className="text">
          <Markdown text={item.text} streaming={item.status === "running"} />
        </div>
      ) : null}
      {item.status === "failed" && item.error ? (
        <p className="error">{item.error.message}</p>
      ) : null}
      {item.status !== "running" ? (
        <p className="meta">
          {item.status === "stopped" || item.interrupted ? "已停止 · " : ""}
          {meta}
          {item.text ? (
            <CopyButton getText={() => item.text} className="reply-copy" />
          ) : null}
        </p>
      ) : null}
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

function MessageMenu({ onFork }: { onFork: () => void }) {
  const [open, setOpen] = useState(false);
  return (
    <span className="msg-menu">
      <button
        type="button"
        className="msg-more"
        aria-label="更多選項"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        onBlur={() => setTimeout(() => setOpen(false), 150)}
      >
        <MoreHorizontal size={16} />
      </button>
      {open ? (
        <span className="msg-pop" role="menu">
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setOpen(false);
              onFork();
            }}
          >
            <GitBranch size={14} />
            從這裡開新對話
          </button>
        </span>
      ) : null}
    </span>
  );
}

export function Messages(props: {
  items: ChatItem[];
  pending: PendingMessage[];
  /** Messages waiting for the running turn to end: faint bubbles at the end. */
  queue?: QueuedMessage[];
  onRetry: (clientId: string) => void;
  /** Start a new thread from the message ending at this seq; not offered if missing. */
  onFork?: (seq: number) => void;
  /** The members of a group chat, to label who answered. */
  members?: Bot[];
}) {
  const { items, pending, queue = [], onRetry, onFork, members = [] } = props;
  const tags = speakerTags(items);
  return (
    <>
      {items.map((i, at) =>
        i.kind === "notice" ? (
          <p key={`n${i.seq}`} className="notice" data-seq={i.seq}>
            {i.text}
          </p>
        ) : i.kind === "user" ? (
          <div key={`u${i.seq}`} className="msg-row user" data-seq={i.seq}>
            {onFork ? <MessageMenu onFork={() => onFork(i.seq)} /> : null}
            <div className="bubble">
              {i.text ? <Linkify text={i.text} /> : null}
              <Files files={i.attachments} />
            </div>
          </div>
        ) : (
          <div key={`b${i.turn_id}`} className="msg-row" data-seq={i.seq}>
            <Reply
              item={i}
              who={
                tags[at] ? members.find((m) => m.id === i.speaker) : undefined
              }
            />
            {onFork && i.status !== "running" ? (
              <MessageMenu onFork={() => onFork(i.end_seq)} />
            ) : null}
          </div>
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

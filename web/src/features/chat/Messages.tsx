import { GitBranch, MoreHorizontal } from "lucide-react";
import { useState } from "react";
import type { ChatItem } from "../../lib/api";
import { metaLine, type PendingMessage } from "./chatState";

type BotItem = Extract<ChatItem, { kind: "bot" }>;

function Reply({ item }: { item: BotItem }) {
  const meta = metaLine(item);
  return (
    <div className="reply">
      {item.notes.map((n) => (
        <p key={n} className="note">
          {n}
        </p>
      ))}
      {item.text ? <p className="serif text">{item.text}</p> : null}
      {item.status === "failed" && item.error ? (
        <p className="error">{item.error.message}</p>
      ) : null}
      {item.status !== "running" ? (
        <p className="meta">
          {item.status === "stopped" || item.interrupted ? "已停止 · " : ""}
          {meta}
        </p>
      ) : null}
    </div>
  );
}

function MessageMenu({ onFork }: { onFork: () => void }) {
  const [open, setOpen] = useState(false);
  return (
    <span className="msg-menu">
      <button
        type="button"
        className="msg-more"
        aria-label="這則訊息的選項"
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
  onRetry: (clientId: string) => void;
  /** Start a new thread from the message ending at this seq; not offered if missing. */
  onFork?: (seq: number) => void;
}) {
  const { items, pending, onRetry, onFork } = props;
  return (
    <>
      {items.map((i) =>
        i.kind === "user" ? (
          <div key={`u${i.seq}`} className="msg-row user" data-seq={i.seq}>
            {onFork ? <MessageMenu onFork={() => onFork(i.seq)} /> : null}
            <div className="bubble">{i.text}</div>
          </div>
        ) : (
          <div key={`b${i.turn_id}`} className="msg-row" data-seq={i.seq}>
            <Reply item={i} />
            {onFork && i.status !== "running" ? (
              <MessageMenu onFork={() => onFork(i.end_seq)} />
            ) : null}
          </div>
        ),
      )}
      {pending.map((p) => (
        <div
          key={`p${p.clientId}`}
          className={p.failed ? "bubble failed" : "bubble pending"}
        >
          {p.text}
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
      ))}
    </>
  );
}

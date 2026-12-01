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

export function Messages(props: {
  items: ChatItem[];
  pending: PendingMessage[];
  onRetry: (clientId: string) => void;
}) {
  const { items, pending, onRetry } = props;
  return (
    <>
      {items.map((i) =>
        i.kind === "user" ? (
          <div key={`u${i.seq}`} className="bubble">
            {i.text}
          </div>
        ) : (
          <Reply key={`b${i.turn_id}`} item={i} />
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

import type { ChatItem } from "../../lib/api";
import { metaLine } from "./chatState";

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

export function Messages({ items }: { items: ChatItem[] }) {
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
    </>
  );
}

import { GripVertical } from "lucide-react";
import { useState } from "react";
import { BotFace } from "../../../avatar/BotFace";
import { ApiError, api, type Bot } from "../../../lib/api";
import { moveMember, toggleMember } from "./members";

/** One row per Bot: tick to make it a member, drag the ticked ones to set who speaks first. */
export function GroupMembers({
  chat,
  bots,
  initial,
}: {
  chat: number;
  bots: Bot[];
  initial: number[];
}) {
  const [members, setMembers] = useState(initial);
  const [error, setError] = useState("");
  const [dragging, setDragging] = useState<number | null>(null);
  const live = bots.filter((b) => b.kind === "bot");
  // Members in speaking order first, then the Bots that are not in.
  const rows = [
    ...members.flatMap((id) => live.filter((b) => b.id === id)),
    ...live.filter((b) => !members.includes(b.id)),
  ];

  async function save(next: number[]) {
    const before = members;
    setMembers(next);
    setError("");
    try {
      await api.setGroupMembers(chat, next);
    } catch (e) {
      setMembers(before);
      setError(e instanceof ApiError ? e.message : "存不起來");
    }
  }

  return (
    <section className="card">
      <h3>群組成員</h3>
      <p className="sub">勾選的 Bot 會依下面的順序輪流回答；拖曳可以調順序。</p>
      <ul className="member-list">
        {rows.map((b) => {
          const on = members.includes(b.id);
          return (
            <li
              key={b.id}
              className={`member-row${dragging === b.id ? " dragging" : ""}`}
              draggable={on}
              onDragStart={() => setDragging(b.id)}
              onDragEnd={() => setDragging(null)}
              onDragOver={(e) => on && e.preventDefault()}
              onDrop={() => {
                if (dragging !== null)
                  void save(moveMember(members, dragging, b.id));
                setDragging(null);
              }}
            >
              <span className="grip" aria-hidden="true">
                {on ? <GripVertical size={16} /> : null}
              </span>
              <label>
                <input
                  type="checkbox"
                  checked={on}
                  onChange={() => void save(toggleMember(members, b.id))}
                />
                <BotFace face={b.face} scale={1.5} />
                <span>{b.name}</span>
              </label>
            </li>
          );
        })}
      </ul>
      {error && <p className="msg bad">{error}</p>}
    </section>
  );
}

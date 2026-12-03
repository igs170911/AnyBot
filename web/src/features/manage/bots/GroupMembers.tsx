import { useState } from "react";
import { BotFace } from "../../../avatar/BotFace";
import { t, useT } from "../../../i18n";
import { api, type Bot } from "../../../lib/api";
import { ListRow } from "../../../ui/ListRow";
import { RowActions } from "../../../ui/RowActions";
import { Section } from "../../../ui/Section";
import { Toggle } from "../../../ui/Toggle";
import { saving } from "../../../ui/toastStore";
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
  useT();
  const [members, setMembers] = useState(initial);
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
    const saved = await saving(() => api.setGroupMembers(chat, next));
    if (saved === undefined) setMembers(before);
  }

  return (
    <Section title={t("bots.groupMembers")} hint={t("bots.groupHint")}>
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
              <ListRow
                lead={<BotFace face={b.face} scale={1.5} />}
                title={b.name}
                actions={
                  <RowActions
                    toggle={
                      <Toggle
                        label={b.name}
                        on={on}
                        onChange={() => void save(toggleMember(members, b.id))}
                      />
                    }
                  />
                }
              />
            </li>
          );
        })}
      </ul>
    </Section>
  );
}

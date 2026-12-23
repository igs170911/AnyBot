import { ChevronDown, ChevronRight } from "lucide-react";
import { type ReactNode, useState } from "react";
import { api, type Bot, type Group } from "../../lib/api";
import { RowButton } from "../../ui/RowButton";
import type { NewGroup } from "./BotMenu";
import { BotRow } from "./BotRow";
import { GroupHead } from "./GroupHead";
import { useCompactRail } from "./railCompact";
import {
  groupKey,
  LOOSE,
  readCollapsed,
  saveCollapsed,
  sectionsOf,
} from "./railState";
import type { Answering } from "./useAnswering";

/** A block that takes a Bot row dropped on it and moves the Bot into `groupId`. */
function DropZone({
  groupId,
  changed,
  label,
  children,
}: {
  groupId: number | null;
  changed: () => void;
  label: string;
  children: ReactNode;
}) {
  const [over, setOver] = useState(false);
  return (
    <section
      className={`bot-group${over ? " drop" : ""}`}
      aria-label={label}
      onDragOver={(e) => {
        if (!e.dataTransfer.types.includes("text/bot-id")) return;
        e.preventDefault();
        setOver(true);
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => {
        e.preventDefault();
        setOver(false);
        const id = Number(e.dataTransfer.getData("text/bot-id"));
        if (!Number.isInteger(id)) return;
        api
          .updateBot(id, { group_id: groupId })
          .then(changed)
          .catch(() => {});
      }}
    >
      {children}
    </section>
  );
}

/** The Bots that are not pinned: loose ones first under "Bot", then each section. */
export function BotGroups(props: {
  bots: Bot[];
  answering: Answering;
  groups: Group[];
  current?: number;
  /** The conversation open now. */
  open?: number;
  changed: () => void;
  newGroup: NewGroup;
}) {
  const { bots, answering, groups, current, changed, newGroup } = props;
  const [collapsed, setCollapsed] = useState(readCollapsed);
  const compact = useCompactRail();
  const sections = sectionsOf(bots, groups);
  const flip = (key: string) => {
    const next = new Set(collapsed);
    if (!next.delete(key)) next.add(key);
    saveCollapsed(next);
    setCollapsed(next);
  };
  const rows = (list: Bot[]) => (
    <ul>
      {list.map((b) => (
        <BotRow
          key={b.id}
          bot={b}
          bots={bots}
          answering={answering}
          groups={groups}
          changed={changed}
          newGroup={newGroup}
          current={current}
          open={props.open}
        />
      ))}
    </ul>
  );
  return (
    <div className="rail-groups">
      {sections.loose.length > 0 && (
        <DropZone groupId={null} changed={changed} label="Bot">
          <div className="group-head">
            <RowButton
              className="group-toggle"
              aria-expanded={!collapsed.has(LOOSE)}
              title={compact ? "Bot" : undefined}
              onClick={() => flip(LOOSE)}
            >
              {collapsed.has(LOOSE) ? (
                <ChevronRight size={14} />
              ) : (
                <ChevronDown size={14} />
              )}
              <span className="rail-label">Bot</span>
            </RowButton>
          </div>
          {!collapsed.has(LOOSE) && rows(sections.loose)}
        </DropZone>
      )}
      {sections.groups.map(({ group, bots: inside }, i) => {
        const key = groupKey(group.id);
        const folded = collapsed.has(key);
        return (
          <DropZone
            key={group.id}
            groupId={group.id}
            changed={changed}
            label={group.name}
          >
            <GroupHead
              group={group}
              collapsed={folded}
              toggle={() => flip(key)}
              first={i === 0}
              last={i === groups.length - 1}
              changed={changed}
            />
            {!folded && rows(inside)}
          </DropZone>
        );
      })}
    </div>
  );
}

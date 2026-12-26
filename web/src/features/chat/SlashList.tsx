import {
  ClipboardList,
  ListChecks,
  type LucideIcon,
  MessageCircleQuestion,
  Puzzle,
  SquareTerminal,
  Target,
} from "lucide-react";
import type { RefObject } from "react";
import { t, useT } from "../../i18n";
import type { SlashSkill } from "../../lib/api";
import { RowButton } from "../../ui/RowButton";
import { usePlacement } from "../../ui/usePlacement";

const ICONS: Record<string, LucideIcon> = {
  btw: MessageCircleQuestion,
  goal: Target,
  plan: ClipboardList,
  check: ListChecks,
};

/** The skills matching what follows the `/`, to pick with the arrow keys (FR-chat-6). */
export function SlashList({
  matches,
  active,
  pick,
  anchor,
}: {
  matches: SlashSkill[];
  active: number;
  pick: (s: SlashSkill) => void;
  /** The input box it opens above. */
  anchor: RefObject<HTMLElement | null>;
}) {
  useT();
  const pop = usePlacement<HTMLUListElement>(true, anchor, { side: "above" });
  return (
    <ul
      className="mention-list slash-list"
      aria-label={t("skills.slash.label")}
      ref={pop}
    >
      {matches.map((s, i) => {
        const Icon = s.agent ? SquareTerminal : (ICONS[s.name] ?? Puzzle);
        return (
          <li key={s.id}>
            <RowButton
              className={i === active ? "on" : ""}
              tabIndex={-1}
              aria-current={i === active}
              title={s.description}
              onMouseDown={(e) => {
                e.preventDefault();
                pick(s);
              }}
            >
              <Icon size={16} aria-hidden="true" />
              <b>{s.name}</b>
              {s.hint ? <span className="slash-hint">{s.hint}</span> : null}
              {s.agent ? <span className="slash-from">{s.agent}</span> : null}
            </RowButton>
          </li>
        );
      })}
    </ul>
  );
}

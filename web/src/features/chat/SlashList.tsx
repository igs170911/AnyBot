import { Puzzle } from "lucide-react";
import type { RefObject } from "react";
import { t, useT } from "../../i18n";
import type { SlashSkill } from "../../lib/api";
import { Button } from "../../ui/Button";
import { usePlacement } from "../../ui/usePlacement";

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
      {matches.map((s, i) => (
        <li key={s.id}>
          <Button
            variant="ghost"
            className={i === active ? "on" : ""}
            tabIndex={-1}
            aria-current={i === active}
            title={s.description}
            onMouseDown={(e) => {
              e.preventDefault();
              pick(s);
            }}
          >
            <Puzzle size={16} aria-hidden="true" />
            <b>{s.name}</b>
            {s.hint ? <span className="slash-hint">{s.hint}</span> : null}
          </Button>
        </li>
      ))}
    </ul>
  );
}

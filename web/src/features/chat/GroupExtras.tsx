import { Plus, Users } from "lucide-react";
import { type RefObject, useEffect, useRef, useState } from "react";
import { t, useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { MENU, MenuItem } from "../../ui/Menu";
import { RowButton } from "../../ui/RowButton";
import { usePlacement } from "../../ui/usePlacement";

/** The composer's ＋: its first line names the members and opens the group's settings. */
export function GroupPlus({ chat, members }: { chat: Bot; members: Bot[] }) {
  useT();
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  const pop = usePlacement<HTMLSpanElement>(open, box);
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open]);
  return (
    <span ref={box} className="composer-plus">
      <RowButton
        className="round"
        aria-label={t("chat.composer.more")}
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <Plus size={18} />
      </RowButton>
      {open ? (
        <span className={MENU} role="menu" ref={pop}>
          <MenuItem
            icon={Users}
            href={`#/manage/bot/${chat.id}`}
            label={t("chat.composer.membersLine", {
              names: members
                .map((m) => m.name)
                .join(t("chat.composer.nameSep")),
            })}
          />
        </span>
      ) : null}
    </span>
  );
}

/** The members matching what follows the `@`, to pick with the arrow keys. */
export function MentionList({
  matches,
  label,
  active,
  pick,
  anchor,
}: {
  matches: { id: number; name: string }[];
  /** What the list is of: the members, or the Bots that can be asked. */
  label: string;
  active: number;
  pick: (b: { id: number; name: string }) => void;
  /** The input box it opens above. */
  anchor: RefObject<HTMLElement | null>;
}) {
  useT();
  const pop = usePlacement<HTMLUListElement>(true, anchor, { side: "above" });
  return (
    <ul className="mention-list" aria-label={label} ref={pop}>
      {matches.map((m, i) => (
        <li key={m.id}>
          <RowButton
            className={i === active ? "on" : ""}
            tabIndex={-1}
            aria-current={i === active}
            onMouseDown={(e) => {
              e.preventDefault();
              pick(m);
            }}
          >
            {m.name}
          </RowButton>
        </li>
      ))}
    </ul>
  );
}

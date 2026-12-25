import { List, MessageSquare } from "lucide-react";
import { type RefObject, useEffect, useMemo, useState } from "react";
import { t, useT } from "../../i18n";
import type { ChatItem } from "../../lib/api";
import { MENU, MenuItem } from "../../ui/Menu";
import { RowButton } from "../../ui/RowButton";
import { usePopover } from "../../ui/usePopover";
import { questionAbove, questionsOf } from "./questions";
import "./questionBar.css";

/** The height the line takes over the answer, with some air under it. */
const ROOM_PX = 56;

/**
 * Over a long answer: the question it belongs to, one press from it, and the
 * list of every question so far. Not there while that question is in view.
 */
export function QuestionBar({
  scroller,
  items,
  leave,
}: {
  scroller: RefObject<HTMLDivElement | null>;
  items: ChatItem[];
  /** Called before going back: the view stops following the newest text. */
  leave: () => void;
}) {
  useT();
  const questions = useMemo(() => questionsOf(items), [items]);
  const [at, setAt] = useState<number | null>(null);
  const pop = usePopover<HTMLDivElement>({ align: "end" });

  useEffect(() => {
    const box = scroller.current;
    if (!box) return;
    let frame = 0;
    const look = () => {
      frame = 0;
      const rows = questions.flatMap(({ seq }) => {
        const el = box.querySelector(`.msg-row.user[data-seq="${seq}"]`);
        if (!el) return [];
        const { top, bottom } = el.getBoundingClientRect();
        // not laid out yet: it says nothing about where it is
        return bottom > top ? [{ seq, top, bottom }] : [];
      });
      setAt(questionAbove(rows, box.getBoundingClientRect().top, ROOM_PX));
    };
    const later = () => {
      frame ||= requestAnimationFrame(look);
    };
    later();
    box.addEventListener("scroll", later, { passive: true });
    return () => {
      box.removeEventListener("scroll", later);
      cancelAnimationFrame(frame);
    };
  }, [questions, scroller]);

  const now = questions.find((q) => q.seq === at);
  if (!now) return null;
  const to = (seq: number) => {
    pop.setOpen(false);
    leave();
    scroller.current
      ?.querySelector(`.msg-row.user[data-seq="${seq}"]`)
      ?.scrollIntoView({ block: "start", behavior: "smooth" });
  };
  return (
    <div className="q-bar">
      <div className="q-bar-line" ref={pop.ref}>
        <RowButton
          className="q-bar-now"
          title={t("chat.msg.toQuestion")}
          onClick={() => to(now.seq)}
        >
          {now.label}
        </RowButton>
        {questions.length > 1 ? (
          <RowButton
            className="q-bar-all"
            aria-label={t("chat.msg.questions")}
            title={t("chat.msg.questions")}
            aria-haspopup="menu"
            aria-expanded={pop.open}
            onClick={() => pop.setOpen(!pop.open)}
          >
            <List size={16} aria-hidden="true" />
          </RowButton>
        ) : null}
        {pop.open ? (
          <div
            className={`${MENU} q-bar-menu`}
            role="menu"
            aria-label={t("chat.msg.questions")}
            ref={pop.popRef}
          >
            {questions.map((q) => (
              <MenuItem
                key={q.seq}
                icon={MessageSquare}
                label={q.label}
                className={q.seq === at ? "open" : undefined}
                onSelect={() => to(q.seq)}
              />
            ))}
          </div>
        ) : null}
      </div>
    </div>
  );
}

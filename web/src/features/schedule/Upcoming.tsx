import { CalendarClock } from "lucide-react";
import type { MouseEvent } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import type { Schedule } from "../../lib/api/schedule";
import { repeatText, whenText } from "../../lib/scheduleRule";
import { EmptyState } from "../../ui/EmptyState";
import { ListRow } from "../../ui/ListRow";
import { RowButton } from "../../ui/RowButton";
import { Section } from "../../ui/Section";
import { Avatar } from "./Avatar";

/** 即將執行: each schedule's next time, within 14 days, at most six (FR-sch-16). */
export function Upcoming({
  list,
  now,
  bots,
  open,
  onContextMenu,
}: {
  list: Schedule[];
  now: number;
  bots: Bot[];
  open: (s: Schedule) => void;
  onContextMenu?: (e: MouseEvent, s: Schedule) => void;
}) {
  const t = useT();
  return (
    <Section title={t("schedule.upcoming")}>
      {list.length === 0 ? (
        <EmptyState icon={CalendarClock} text={t("schedule.upcomingNone")} />
      ) : (
        <ul className="sch-upcoming">
          {list.map((s) => (
            <li key={s.id}>
              <RowButton
                className="sch-up-row"
                onClick={() => open(s)}
                onContextMenu={
                  onContextMenu
                    ? (ev) => {
                        ev.preventDefault();
                        onContextMenu(ev, s);
                      }
                    : undefined
                }
              >
                <ListRow
                  lead={<Avatar bots={bots} bot={s.bot} scale={2} />}
                  title={s.name}
                  meta={[
                    whenText(s.next_ms ?? now, now, t),
                    repeatText(s.rule, t),
                  ]}
                />
              </RowButton>
            </li>
          ))}
        </ul>
      )}
    </Section>
  );
}

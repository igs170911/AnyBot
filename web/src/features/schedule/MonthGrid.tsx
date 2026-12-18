import { type MouseEvent, useEffect, useRef } from "react";
import { useT } from "../../i18n";
import { DAYS } from "../../lib/api/schedule";
import { EventChip } from "../../ui/EventChip";
import { RowButton } from "../../ui/RowButton";
import { addDays, clock, dayStart } from "./dates";
import { dateAtHour } from "./formRule";
import { type Entry, ofDay } from "./model";

const CELL_MAX = 3;

/**
 * Six weeks from the Monday before the 1st: at most three 「時間 名稱」 a day,
 * then 「還有 N 個」; a day outside the month is grey; clicking a day opens it
 * in the day view (FR-sch-13).
 */
export function MonthGrid({
  from,
  month,
  list,
  now,
  pick,
  openDay,
  onEntryMenu,
  onSlotMenu,
}: {
  from: number;
  /** The month shown, 0 to 11. */
  month: number;
  list: Entry[];
  now: number;
  pick: (e: Entry) => void;
  openDay: (day: number) => void;
  onEntryMenu?: (e: MouseEvent, entry: Entry) => void;
  onSlotMenu?: (pos: { x: number; y: number }, at: number) => void;
}) {
  const t = useT();
  const gridRef = useRef<HTMLDivElement>(null);
  const today = dayStart(now);
  const cells = [...Array(42).keys()].map((i) => addDays(from, i));

  useEffect(() => {
    const el = gridRef.current;
    if (!el || !onSlotMenu) return;
    const handle = (ev: globalThis.MouseEvent) => {
      if (ev.defaultPrevented) return;
      const cell = (ev.target as HTMLElement | null)?.closest<HTMLElement>(
        "[data-slot-at]",
      );
      const raw = cell?.dataset.slotAt;
      if (!raw) return;
      ev.preventDefault();
      onSlotMenu({ x: ev.clientX, y: ev.clientY }, Number(raw));
    };
    el.addEventListener("contextmenu", handle);
    return () => el.removeEventListener("contextmenu", handle);
  }, [onSlotMenu]);

  return (
    <div ref={gridRef} className="sch-month">
      {DAYS.map((d) => (
        <span key={d} className="sch-col-head">
          {t(`schedule.wd.${d}`)}
        </span>
      ))}
      {cells.map((d) => {
        const date = new Date(d);
        const here = ofDay(list, d);
        const cls = [
          "sch-mcell",
          d === today ? "sch-today" : "",
          date.getMonth() !== month ? "sch-out" : "",
        ].join(" ");
        return (
          <div key={d} data-slot-at={dateAtHour(d, 9)} className={cls}>
            <RowButton className="sch-mday" onClick={() => openDay(d)}>
              {date.getDate()}
            </RowButton>
            {here.slice(0, CELL_MAX).map((e) => (
              <EventChip
                key={e.key}
                kind={e.kind}
                time={clock(e.at)}
                title={e.name}
                tags={e.tags}
                line
                onClick={() => pick(e)}
                onContextMenu={
                  onEntryMenu
                    ? (ev) => {
                        ev.preventDefault();
                        ev.stopPropagation();
                        onEntryMenu(ev, e);
                      }
                    : undefined
                }
              />
            ))}
            {here.length > CELL_MAX ? (
              <RowButton className="sch-more" onClick={() => openDay(d)}>
                {t("schedule.more", { n: here.length - CELL_MAX })}
              </RowButton>
            ) : null}
          </div>
        );
      })}
    </div>
  );
}

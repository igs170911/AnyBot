import { type MouseEvent, useEffect, useRef } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { EventChip } from "../../ui/EventChip";
import { RowButton } from "../../ui/RowButton";
import { Avatar } from "./Avatar";
import { addDays, clock, dayOf, dayStart, pad } from "./dates";
import { dateAtHour } from "./formRule";
import { bandOf, bands, type Entry, ofDay } from "./model";

/** Most entries in one cell before 「還有 N 個」. */
const CELL_MAX = 3;

/**
 * The week (seven columns from Monday) or day grid: two-hour bands down the
 * left, the entries of each day and band in their cell (FR-sch-13, 14).
 */
export function Grid({
  from,
  days,
  list,
  now,
  bots,
  pick,
  openDay,
  onEntryMenu,
  onSlotMenu,
}: {
  from: number;
  days: number;
  list: Entry[];
  now: number;
  bots: Bot[];
  pick: (e: Entry) => void;
  openDay: (day: number) => void;
  onEntryMenu?: (e: MouseEvent, entry: Entry) => void;
  onSlotMenu?: (pos: { x: number; y: number }, at: number) => void;
}) {
  const t = useT();
  const gridRef = useRef<HTMLDivElement>(null);
  const cols = [...Array(days).keys()].map((i) => addDays(from, i));
  const rows = bands(list);
  // a day has room for all of them; 「還有 N 個」 would open the same day
  const cap = days === 1 ? Number.POSITIVE_INFINITY : CELL_MAX;
  const today = dayStart(now);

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
    <div
      ref={gridRef}
      className="sch-grid"
      style={{ gridTemplateColumns: `56px repeat(${days}, minmax(0, 1fr))` }}
    >
      <span className="sch-corner" />
      {cols.map((d) => {
        const date = new Date(d);
        return (
          <span
            key={d}
            className={d === today ? "sch-col-head sch-today" : "sch-col-head"}
          >
            {t("schedule.colHead", {
              w: t(`schedule.wd.${dayOf(d)}`),
              m: date.getMonth() + 1,
              d: date.getDate(),
            })}
          </span>
        );
      })}
      {rows.map((h) => (
        <Band key={h} hour={h}>
          {cols.map((d) => {
            const here = ofDay(list, d).filter((e) => bandOf(e.at, rows) === h);
            return (
              <div
                key={d}
                data-slot-at={dateAtHour(d, h)}
                className={d === today ? "sch-cell sch-today" : "sch-cell"}
              >
                {here.slice(0, cap).map((e) => (
                  <EventChip
                    key={e.key}
                    kind={e.kind}
                    time={clock(e.at)}
                    title={e.name}
                    tags={e.tags}
                    avatar={<Avatar bots={bots} bot={e.bot} />}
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
                {here.length > cap ? (
                  <RowButton className="sch-more" onClick={() => openDay(d)}>
                    {t("schedule.more", { n: here.length - cap })}
                  </RowButton>
                ) : null}
              </div>
            );
          })}
        </Band>
      ))}
    </div>
  );
}

function Band({ hour, children }: { hour: number; children: React.ReactNode }) {
  return (
    <>
      <span className="sch-hour">{`${pad(hour)}:00`}</span>
      {children}
    </>
  );
}

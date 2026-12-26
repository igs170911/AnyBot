import { useEffect } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import {
  type Calendar,
  type Schedule,
  scheduleApi,
} from "../../lib/api/schedule";
import { onServerEvent } from "../../lib/eventStream";
import { useInfinite } from "../../lib/useInfinite";
import { Button } from "../../ui/Button";
import { ErrorNote } from "../../ui/ErrorNote";
import { EventChip } from "../../ui/EventChip";
import { Skeleton } from "../../ui/Skeleton";
import { Avatar } from "./Avatar";
import { BotFilter } from "./BotFilter";
import { addDays, clock, dayOf, dayStart } from "./dates";
import type { Form } from "./formRule";
import {
  type Entry,
  entries,
  nothingYet,
  ofDay,
  shownFor,
  upcoming,
} from "./model";
import { NoSchedules } from "./NoSchedules";
import { Upcoming } from "./Upcoming";

/** Days before today the list starts, and days in its first stretch (FR-sch-20). */
const BEFORE = 3;
const FIRST = BEFORE + 8;
const MORE = 7;
/** Weeks in a row with nothing in them before it stops loading by itself. */
const QUIET = 4;

type Chunk = { from: number; days: number; cal: Calendar };

/**
 * The phone's schedule (FR-sch-20): 即將執行 on top, then today and every day
 * that has something, from three days ago; scrolling to the end loads seven
 * more days, with no limit. After weeks of nothing a button asks for more.
 */
export function PhoneList({
  now,
  bots,
  picked,
  setPicked,
  pick,
  open,
  add,
}: {
  now: number;
  bots: Bot[];
  picked: number | null;
  setPicked: (bot: number | null) => void;
  pick: (e: Entry) => void;
  open: (s: Schedule) => void;
  add: (start?: Partial<Form>) => void;
}) {
  const t = useT();
  const start = addDays(dayStart(now), -BEFORE);
  const pages = useInfinite<Chunk, number>(String(start), async (cursor) => {
    const from = cursor ?? start;
    const days = cursor === null ? FIRST : MORE;
    const to = addDays(from, days);
    const cal = await scheduleApi.calendar(from, to - 1);
    return { items: [{ from, days, cal }], next: to };
  });
  const { reload } = pages;
  useEffect(
    () => onServerEvent((e) => e.kind.startsWith("flow.") && reload()),
    [reload],
  );
  const first = pages.items[0];
  if (first && nothingYet(first.cal)) return <NoSchedules add={add} />;
  const shown = first ? shownFor(first.cal, bots, picked) : null;
  const chunks = pages.items.map((c) => ({
    ...c,
    cal: shownFor(c.cal, bots, picked).cal,
  }));
  const quiet =
    chunks.length > QUIET &&
    chunks.slice(-QUIET).every((c) => entries(c.cal, t).length === 0);
  return (
    <div className="sch-phone">
      {shown ? (
        <>
          <BotFilter shown={shown} onPick={setPicked} />
          <Upcoming
            list={upcoming(shown.cal, now)}
            now={now}
            bots={bots}
            open={open}
          />
        </>
      ) : null}
      {chunks.map((c) => (
        <Days key={c.from} chunk={c} now={now} bots={bots} pick={pick} />
      ))}
      {pages.failed ? (
        <ErrorNote text={t("schedule.loadFailed")} retry={reload} />
      ) : null}
      {pages.loading ? <Skeleton rows={2} /> : null}
      {quiet ? (
        <Button variant="ghost" onClick={pages.more} disabled={pages.loading}>
          {t("schedule.phone.later")}
        </Button>
      ) : (
        <div ref={pages.sentinel} className="pg-end" />
      )}
    </div>
  );
}

function Days({
  chunk,
  now,
  bots,
  pick,
}: {
  chunk: Chunk;
  now: number;
  bots: Bot[];
  pick: (e: Entry) => void;
}) {
  const t = useT();
  const today = dayStart(now);
  const list = entries(chunk.cal, t);
  return [...Array(chunk.days).keys()].map((i) => {
    const d = addDays(chunk.from, i);
    const date = new Date(d);
    const here = ofDay(list, d);
    if (here.length === 0 && d !== today) return null;
    const p = {
      m: date.getMonth() + 1,
      d: date.getDate(),
      w: t(`schedule.wd.${dayOf(d)}`),
    };
    const head =
      d === today
        ? t("schedule.phone.todayHead", p)
        : t("schedule.phone.dayHead", p);
    return (
      <section key={d} className="sch-pday" aria-label={head}>
        <h2 className="sch-phead">{head}</h2>
        {here.length === 0 ? (
          <p className="sch-none">{t("schedule.dayNone")}</p>
        ) : null}
        {here.map((e) => (
          <EventChip
            key={e.key}
            kind={e.kind}
            time={clock(e.at)}
            title={e.name}
            tags={e.tags}
            avatar={<Avatar bots={bots} bot={e.bot} scale={1.5} />}
            onClick={() => pick(e)}
          />
        ))}
      </section>
    );
  });
}

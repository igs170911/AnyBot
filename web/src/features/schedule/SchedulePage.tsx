import { ChevronLeft, ChevronRight, Plus } from "lucide-react";
import { useState } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import type { Schedule } from "../../lib/api/schedule";
import { go } from "../../lib/router";
import { takeScheduleDraft } from "../../lib/scheduleDraft";
import { Button } from "../../ui/Button";
import { ErrorNote } from "../../ui/ErrorNote";
import { IconButton } from "../../ui/IconButton";
import { Page } from "../../ui/Page";
import { Segmented } from "../../ui/Segmented";
import { Skeleton } from "../../ui/Skeleton";
import { PHONE, useMedia } from "../../ui/useMedia";
import { addDays, span, step, type View } from "./dates";
import { type Form, newForm } from "./formRule";
import { Grid } from "./Grid";
import { MonthGrid } from "./MonthGrid";
import { type Entry, entries, upcoming } from "./model";
import { PhoneList } from "./PhoneList";
import { rangeText } from "./rangeText";
import { ScheduleCard } from "./ScheduleCard";
import { ScheduleForm } from "./ScheduleForm";
import { Upcoming } from "./Upcoming";
import { useCalendar } from "./useCalendar";
import "./schedule.css";

/** What the page has open over the calendar: a card, or the form. */
type Open = { schedule: Schedule; entry?: Entry } | { form: Form } | null;

/**
 * 自動化 › 日程 (wiki 17): the week (default), day or month calendar of every
 * scheduled workflow, 即將執行 beside it, and a list on a phone.
 */
export function SchedulePage({ bots }: { bots: Bot[] }) {
  const t = useT();
  const phone = useMedia(PHONE);
  const [view, setView] = useState<View>("week");
  const [at, setAt] = useState(() => Date.now());
  const now = Date.now();
  const [open, setOpen] = useState<Open>(() => {
    const d = takeScheduleDraft();
    return d ? { form: newForm(now, String(d.bot), d.task) } : null;
  });
  const pick = (e: Entry) => {
    if (e.run?.thread_id && e.bot !== null)
      go(`#/chat/${e.bot}/${e.run.thread_id}`);
    else if (e.schedule) setOpen({ schedule: e.schedule, entry: e });
  };
  const openDay = (d: number) => {
    setView("day");
    setAt(d);
  };
  return (
    <Page
      kind="full"
      title={t("schedule.title")}
      tabs={
        <Segmented<"schedule" | "flows">
          label={t("schedule.tabsLabel")}
          value="schedule"
          onChange={(v) => v === "flows" && go("#/automation")}
          options={[
            { value: "schedule", label: t("schedule.tabs.schedule") },
            { value: "flows", label: t("schedule.tabs.flows") },
          ]}
        />
      }
      actions={
        <Button onClick={() => setOpen({ form: newForm(Date.now()) })}>
          <Plus size={16} />
          {t("schedule.add")}
        </Button>
      }
    >
      {phone ? (
        <PhoneList
          now={now}
          bots={bots}
          pick={pick}
          open={(s) => setOpen({ schedule: s })}
        />
      ) : (
        <Desk
          view={view}
          at={at}
          now={now}
          bots={bots}
          setView={setView}
          setAt={setAt}
          pick={pick}
          openDay={openDay}
          openSchedule={(s) => setOpen({ schedule: s })}
        />
      )}
      {open && "form" in open ? (
        <ScheduleForm
          bots={bots.filter((b) => b.kind === "bot")}
          start={open.form}
          onClose={() => setOpen(null)}
        />
      ) : null}
      {open && "schedule" in open ? (
        <ScheduleCard
          schedule={open.schedule}
          entry={open.entry}
          bots={bots}
          now={now}
          onClose={() => setOpen(null)}
        />
      ) : null}
    </Page>
  );
}

function Desk({
  view,
  at,
  now,
  bots,
  setView,
  setAt,
  pick,
  openDay,
  openSchedule,
}: {
  view: View;
  at: number;
  now: number;
  bots: Bot[];
  setView: (v: View) => void;
  setAt: (ms: number) => void;
  pick: (e: Entry) => void;
  openDay: (d: number) => void;
  openSchedule: (s: Schedule) => void;
}) {
  const t = useT();
  const { from, days } = span(view, at);
  const { cal, error, reload } = useCalendar(from, addDays(from, days));
  const list = cal ? entries(cal, t) : [];
  return (
    <>
      <div className="sch-bar">
        <IconButton
          icon={ChevronLeft}
          label={t("schedule.prev")}
          onClick={() => setAt(step(view, at, -1))}
        />
        <Button variant="ghost" onClick={() => setAt(Date.now())}>
          {t("schedule.today")}
        </Button>
        <IconButton
          icon={ChevronRight}
          label={t("schedule.next")}
          onClick={() => setAt(step(view, at, 1))}
        />
        <span className="sch-range">{rangeText(view, at, t)}</span>
        <span className="pg-fill" />
        <Segmented<View>
          label={t("schedule.viewLabel")}
          value={view}
          onChange={setView}
          options={[
            { value: "day", label: t("schedule.views.day") },
            { value: "week", label: t("schedule.views.week") },
            { value: "month", label: t("schedule.views.month") },
          ]}
        />
      </div>
      {error ? <ErrorNote text={error} retry={() => void reload()} /> : null}
      <div className="sch-body">
        <div className="sch-main">
          {cal === null && !error ? (
            <Skeleton rows={6} />
          ) : view === "month" ? (
            <MonthGrid
              from={from}
              month={new Date(at).getMonth()}
              list={list}
              now={now}
              pick={pick}
              openDay={openDay}
            />
          ) : (
            <Grid
              from={from}
              days={days}
              list={list}
              now={now}
              bots={bots}
              pick={pick}
              openDay={openDay}
            />
          )}
          {view === "day" && cal && list.length === 0 ? (
            <p className="sch-none">{t("schedule.dayNone")}</p>
          ) : null}
        </div>
        <aside className="sch-aside">
          <Upcoming
            list={cal ? upcoming(cal, now) : []}
            now={now}
            bots={bots}
            open={openSchedule}
          />
        </aside>
      </div>
    </>
  );
}

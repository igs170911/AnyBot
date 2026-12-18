import { ChevronLeft, ChevronRight, Plus } from "lucide-react";
import { type MouseEvent, useState } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { flowRunsApi } from "../../lib/api/flowRuns";
import { flowsApi } from "../../lib/api/flows";
import { type Schedule, scheduleApi } from "../../lib/api/schedule";
import { go } from "../../lib/router";
import { takeScheduleDraft } from "../../lib/scheduleDraft";
import { AutomationTabs } from "../../ui/AutomationTabs";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { ErrorNote } from "../../ui/ErrorNote";
import { IconButton } from "../../ui/IconButton";
import { Page } from "../../ui/Page";
import { Segmented } from "../../ui/Segmented";
import { Skeleton } from "../../ui/Skeleton";
import { reasonOf, saving, toast } from "../../ui/toastStore";
import { PHONE, useMedia } from "../../ui/useMedia";
import { addDays, span, step, type View } from "./dates";
import {
  type Form,
  formAtSlot,
  formFromSchedule,
  isMultiStepSchedule,
  newForm,
  stepCount,
} from "./formRule";
import { Grid } from "./Grid";
import { MonthGrid } from "./MonthGrid";
import { type Entry, entries, upcoming } from "./model";
import { PhoneList } from "./PhoneList";
import { rangeText } from "./rangeText";
import { ScheduleCard } from "./ScheduleCard";
import { type ContextTarget, ScheduleContextMenu } from "./ScheduleContextMenu";
import { ScheduleForm } from "./ScheduleForm";
import { Upcoming } from "./Upcoming";
import { useCalendar } from "./useCalendar";
import "./schedule.css";

/** What the page has open over the calendar: a card, or the form. */
type Open =
  | { schedule: Schedule; entry?: Entry }
  | { form: Form; editing?: Schedule }
  | null;

type ConfirmDelete = { schedule: Schedule; steps?: number } | null;

/**
 * 自動化 › 日程 (wiki 17): the week (default), day or month calendar of every
 * scheduled workflow, 即將執行 beside it, and a list on a phone.
 */
export function SchedulePage({ bots }: { bots: Bot[] }) {
  const t = useT();
  const phone = useMedia(PHONE);
  const [view, setView] = useState<View>("week");
  const [at, setAt] = useState(() => Date.now());
  const [revision, setRevision] = useState(0);
  const now = Date.now();
  const [open, setOpen] = useState<Open>(() => {
    const d = takeScheduleDraft();
    return d ? { form: newForm(now, String(d.bot), d.task) } : null;
  });
  const [ctx, setCtx] = useState<ContextTarget | null>(null);
  const [confirmDel, setConfirmDel] = useState<ConfirmDelete>(null);

  const bump = () => setRevision((r) => r + 1);
  const pick = (e: Entry) => {
    if (e.run?.thread_id && e.bot !== null)
      go(`#/chat/${e.bot}/${e.run.thread_id}`);
    else if (e.schedule) setOpen({ schedule: e.schedule, entry: e });
  };
  const openDay = (d: number) => {
    setView("day");
    setAt(d);
  };
  const runNow = async (s: Schedule) => {
    try {
      await flowRunsApi.runFlow(s.id);
      bump();
    } catch (e) {
      toast.failed(reasonOf(e));
    }
  };
  const togglePause = async (s: Schedule) => {
    const done = await saving(() =>
      s.paused ? scheduleApi.resume(s.id) : scheduleApi.pause(s.id),
    );
    if (done) bump();
  };
  const editSchedule = (s: Schedule) => {
    setOpen({ form: formFromSchedule(s, Date.now()), editing: s });
  };
  const performDelete = async (s: Schedule) => {
    setConfirmDel(null);
    try {
      await flowsApi.deleteFlow(s.id);
      bump();
      toast.undoable(t("schedule.deleted", { name: s.name }), () => {
        flowsApi
          .restoreFlow(s.id)
          .then(bump)
          .catch(() => toast.failed(t("schedule.restoreFailed")));
      });
    } catch {
      toast.failed(t("schedule.deleteFailed"));
    }
  };
  const requestDelete = async (s: Schedule) => {
    try {
      const flow = await flowsApi.flow(s.id);
      if (isMultiStepSchedule(flow.graph)) {
        setConfirmDel({ schedule: s, steps: stepCount(flow.graph) });
        return;
      }
      await performDelete(s);
    } catch {
      setConfirmDel({ schedule: s });
    }
  };
  const onEntryMenu = (ev: MouseEvent, entry: Entry) => {
    if (!entry.schedule) return;
    setCtx({
      kind: "schedule",
      schedule: entry.schedule,
      entry,
      x: ev.clientX,
      y: ev.clientY,
    });
  };
  const onScheduleMenu = (ev: MouseEvent, schedule: Schedule) => {
    setCtx({
      kind: "schedule",
      schedule,
      x: ev.clientX,
      y: ev.clientY,
    });
  };
  const onSlotMenu = (pos: { x: number; y: number }, slotAt: number) => {
    setCtx({ kind: "slot", at: slotAt, x: pos.x, y: pos.y });
  };

  return (
    <Page
      kind="full"
      title={t("schedule.title")}
      tabs={<AutomationTabs value="schedule" />}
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
          revision={revision}
          setView={setView}
          setAt={setAt}
          pick={pick}
          openDay={openDay}
          openSchedule={(s) => setOpen({ schedule: s })}
          onEntryMenu={onEntryMenu}
          onScheduleMenu={onScheduleMenu}
          onSlotMenu={onSlotMenu}
        />
      )}
      {ctx ? (
        <ScheduleContextMenu
          key={`${ctx.kind}-${ctx.x}-${ctx.y}`}
          target={ctx}
          onClose={() => setCtx(null)}
          onRunNow={(s) => void runNow(s)}
          onTogglePause={(s) => void togglePause(s)}
          onEdit={editSchedule}
          onOpenChat={(botId, threadId) => go(`#/chat/${botId}/${threadId}`)}
          onOpenCanvas={(flowId) => go(`#/automation/${flowId}`)}
          onDelete={(s) => void requestDelete(s)}
          onAddAt={(slotAt) => setOpen({ form: formAtSlot(slotAt) })}
        />
      ) : null}
      {open && "form" in open ? (
        <ScheduleForm
          bots={bots.filter((b) => b.kind === "bot")}
          start={open.form}
          editing={open.editing}
          onClose={() => setOpen(null)}
          onSaved={bump}
        />
      ) : null}
      {open && "schedule" in open ? (
        <ScheduleCard
          schedule={open.schedule}
          entry={open.entry}
          bots={bots}
          now={now}
          onClose={() => setOpen(null)}
          onEdit={editSchedule}
          onDelete={(s) => void requestDelete(s)}
        />
      ) : null}
      {confirmDel ? (
        <Dialog
          title={t("schedule.deleteDialog.title", {
            name: confirmDel.schedule.name,
          })}
          onClose={() => setConfirmDel(null)}
          footer={
            <>
              <Button onClick={() => setConfirmDel(null)}>
                {t("common.cancel")}
              </Button>
              <Button
                variant="danger"
                onClick={() => void performDelete(confirmDel.schedule)}
              >
                {t("schedule.deleteDialog.confirm")}
              </Button>
            </>
          }
        >
          <p>
            {confirmDel.steps !== undefined
              ? t("schedule.deleteDialog.multiBody", { n: confirmDel.steps })
              : t("schedule.deleteDialog.body")}
          </p>
        </Dialog>
      ) : null}
    </Page>
  );
}

function Desk({
  view,
  at,
  now,
  bots,
  revision,
  setView,
  setAt,
  pick,
  openDay,
  openSchedule,
  onEntryMenu,
  onScheduleMenu,
  onSlotMenu,
}: {
  view: View;
  at: number;
  now: number;
  bots: Bot[];
  revision: number;
  setView: (v: View) => void;
  setAt: (ms: number) => void;
  pick: (e: Entry) => void;
  openDay: (d: number) => void;
  openSchedule: (s: Schedule) => void;
  onEntryMenu: (e: MouseEvent, entry: Entry) => void;
  onScheduleMenu: (e: MouseEvent, s: Schedule) => void;
  onSlotMenu: (pos: { x: number; y: number }, at: number) => void;
}) {
  const t = useT();
  const { from, days } = span(view, at);
  const { cal, error, reload } = useCalendar(
    from,
    addDays(from, days),
    revision,
  );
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
              onEntryMenu={onEntryMenu}
              onSlotMenu={onSlotMenu}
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
              onEntryMenu={onEntryMenu}
              onSlotMenu={onSlotMenu}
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
            onContextMenu={onScheduleMenu}
          />
        </aside>
      </div>
    </>
  );
}

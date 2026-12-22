import {
  MessageSquare,
  Pause,
  Pencil,
  Play,
  Plus,
  Trash2,
  Workflow,
} from "lucide-react";
import { useEffect, useRef } from "react";
import { useT } from "../../i18n";
import type { Schedule } from "../../lib/api/schedule";
import { isEscape } from "../../lib/ime";
import { MENU, MenuItem, MenuSep } from "../../ui/Menu";
import { usePlacement } from "../../ui/usePlacement";
import type { Entry } from "./model";

export type ContextTarget =
  | {
      kind: "schedule";
      schedule: Schedule;
      entry?: Entry;
      x: number;
      y: number;
    }
  | { kind: "slot"; at: number; x: number; y: number };

/**
 * Right-click context menu on calendar entries and empty slots. Anchored at
 * the pointer via a fixed zero-size anchor and positioned by `usePlacement`.
 */
export function ScheduleContextMenu({
  target,
  onClose,
  onRunNow,
  onTogglePause,
  onEdit,
  onOpenChat,
  onOpenCanvas,
  onDelete,
  onAddAt,
}: {
  target: ContextTarget;
  onClose: () => void;
  onRunNow: (s: Schedule) => void;
  onTogglePause: (s: Schedule) => void;
  onEdit: (s: Schedule) => void;
  onOpenChat: (botId: number, threadId: number) => void;
  onOpenCanvas: (flowId: number) => void;
  onDelete: (s: Schedule) => void;
  onAddAt: (at: number) => void;
}) {
  const t = useT();
  const anchorRef = useRef<HTMLSpanElement>(null);
  const popRef = usePlacement<HTMLDivElement>(true, anchorRef, {
    align: "start",
    gap: 2,
  });

  useEffect(() => {
    const away = (e: MouseEvent) => {
      if (!popRef.current?.contains(e.target as Node)) onClose();
    };
    const esc = (e: KeyboardEvent) => {
      if (isEscape(e)) onClose();
    };
    const shut = () => onClose();
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    window.addEventListener("scroll", shut, true);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
      window.removeEventListener("scroll", shut, true);
    };
  }, [onClose, popRef]);

  const act = (fn: () => void) => () => {
    onClose();
    fn();
  };

  return (
    <>
      <span
        ref={anchorRef}
        className="sch-ctx-anchor"
        style={{ left: `${target.x}px`, top: `${target.y}px` }}
        aria-hidden="true"
      />
      <div
        ref={popRef}
        className={MENU}
        role="menu"
        aria-label={
          target.kind === "schedule"
            ? t("schedule.menu.label")
            : t("schedule.menu.slotLabel")
        }
      >
        {target.kind === "slot" ? (
          <MenuItem
            icon={Plus}
            label={t("schedule.menu.addHere")}
            onSelect={act(() => onAddAt(target.at))}
          />
        ) : (
          <ScheduleItems
            schedule={target.schedule}
            entry={target.entry}
            act={act}
            onRunNow={onRunNow}
            onTogglePause={onTogglePause}
            onEdit={onEdit}
            onOpenChat={onOpenChat}
            onOpenCanvas={onOpenCanvas}
            onDelete={onDelete}
          />
        )}
      </div>
    </>
  );
}

function ScheduleItems({
  schedule: s,
  entry,
  act,
  onRunNow,
  onTogglePause,
  onEdit,
  onOpenChat,
  onOpenCanvas,
  onDelete,
}: {
  schedule: Schedule;
  entry?: Entry;
  act: (fn: () => void) => () => void;
  onRunNow: (s: Schedule) => void;
  onTogglePause: (s: Schedule) => void;
  onEdit: (s: Schedule) => void;
  onOpenChat: (botId: number, threadId: number) => void;
  onOpenCanvas: (flowId: number) => void;
  onDelete: (s: Schedule) => void;
}) {
  const t = useT();
  const thread = entry?.run?.thread_id ?? null;
  const botId = entry?.bot ?? s.bot;
  return (
    <>
      <MenuItem
        icon={Play}
        label={t("schedule.menu.runNow")}
        onSelect={act(() => onRunNow(s))}
      />
      <MenuItem
        icon={s.paused ? Play : Pause}
        label={s.paused ? t("schedule.menu.resume") : t("schedule.menu.pause")}
        onSelect={act(() => onTogglePause(s))}
      />
      <MenuItem
        icon={Pencil}
        label={t("schedule.menu.edit")}
        onSelect={act(() => onEdit(s))}
      />
      {thread !== null && botId !== null ? (
        <MenuItem
          icon={MessageSquare}
          label={t("schedule.menu.openChat")}
          onSelect={act(() => onOpenChat(botId, thread))}
        />
      ) : null}
      <MenuItem
        icon={Workflow}
        label={t("schedule.menu.openCanvas")}
        onSelect={act(() => onOpenCanvas(s.id))}
      />
      <MenuSep />
      <MenuItem
        icon={Trash2}
        label={t("schedule.menu.delete")}
        danger
        onSelect={act(() => onDelete(s))}
      />
    </>
  );
}

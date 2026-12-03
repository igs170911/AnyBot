import {
  ChevronDown,
  ChevronRight,
  Eye,
  Pencil,
  Send,
  Terminal,
} from "lucide-react";
import { BotFace } from "../../avatar/BotFace";
import { useT } from "../../i18n";
import type { Task } from "../../lib/activityApi";
import { statusPill, whenText } from "../../lib/activityState";
import type { Bot } from "../../lib/api";
import { RowButton } from "../../ui/RowButton";
import { StatusPill } from "../../ui/StatusPill";
import { TaskDetail } from "./TaskDetail";

/** The count chips of a row: looked, changed, ran, sent. */
function Chips({ task }: { task: Task }) {
  const t = useT();
  const chip = [
    { n: task.reads, Icon: Eye, label: t("tasks.did.read") },
    { n: task.writes, Icon: Pencil, label: t("tasks.did.wrote") },
    { n: task.runs, Icon: Terminal, label: t("tasks.did.ran") },
    { n: task.sends, Icon: Send, label: t("tasks.did.sent") },
  ];
  return (
    <span className="tk-chips">
      {chip
        .filter((c) => c.n > 0)
        .map(({ n, Icon, label }) => (
          <span key={label} className="tk-chip" title={label}>
            <Icon size={12} />
            {n}
          </span>
        ))}
    </span>
  );
}

/** One task: its status, Bot, request and counts; a click opens what it did. */
export function TaskRow({
  task,
  bot,
  open,
  now,
  onToggle,
}: {
  task: Task;
  bot: Bot | undefined;
  open: boolean;
  now: number;
  onToggle: () => void;
}) {
  const t = useT();
  const Chevron = open ? ChevronDown : ChevronRight;
  return (
    <li className="tk" data-status={task.status} data-open={open}>
      <RowButton className="tk-line" aria-expanded={open} onClick={onToggle}>
        <Chevron size={16} />
        <span className="tk-bot">
          {bot ? <BotFace face={bot.face} scale={2} /> : null}
          <b>{bot?.name ?? ""}</b>
        </span>
        <span className="tk-text">{task.text}</span>
        <Chips task={task} />
        <StatusPill status={statusPill(task.status)}>
          {t(`tasks.status.${task.status}` as "tasks.status.done")}
        </StatusPill>
        {task.stuck ? (
          <span className="tk-stuck">{t("tasks.stuck")}</span>
        ) : null}
        <time className="tk-when">{whenText(task.started_ms, now)}</time>
      </RowButton>
      {open ? <TaskDetail task={task} /> : null}
    </li>
  );
}

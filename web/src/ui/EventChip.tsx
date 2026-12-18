import {
  Check,
  Clock,
  type LucideIcon,
  Pause,
  Square,
  Unplug,
  X,
} from "lucide-react";
import type { MouseEvent, ReactNode } from "react";
import { type Key, useT } from "../i18n";
import "./eventChip.css";

/**
 * What one entry of a calendar is: ran (done, failed, stopped, running,
 * queued, interrupted), still to come (planned), or to come but paused
 * (wiki 17 FR-sch-14).
 */
export type EventKind =
  | "done"
  | "failed"
  | "stopped"
  | "running"
  | "queued"
  | "interrupted"
  | "planned"
  | "paused";

const ICONS: Partial<Record<EventKind, LucideIcon>> = {
  done: Check,
  failed: X,
  stopped: Square,
  queued: Clock,
  interrupted: Unplug,
  paused: Pause,
};

const RAN = new Set<EventKind>([
  "done",
  "failed",
  "stopped",
  "running",
  "queued",
  "interrupted",
]);

/**
 * One calendar entry: the Bot's avatar, the time, a mark for how it went and
 * the name below (`line` puts the name beside the time, for a month cell).
 * Solid when it ran, dashed when still to come, grey when paused; `tags` are small words such as 「手動」.
 */
export function EventChip({
  kind,
  time,
  title,
  avatar,
  tags = [],
  line,
  onClick,
  onContextMenu,
}: {
  kind: EventKind;
  time: string;
  title: string;
  avatar?: ReactNode;
  tags?: string[];
  line?: boolean;
  onClick?: () => void;
  onContextMenu?: (e: MouseEvent<HTMLButtonElement>) => void;
}) {
  const t = useT();
  const Icon = ICONS[kind];
  const state = t(`ui.event.${kind}` as Key);
  const look = RAN.has(kind) ? "ran" : kind;
  return (
    <button
      type="button"
      className={`ev-chip ev-${look} ev-k-${kind}${line ? " ev-line" : ""}`}
      aria-label={[time, title, state, ...tags].join(" ")}
      title={[title, state, ...tags].join(" · ")}
      onClick={onClick}
      onContextMenu={onContextMenu}
    >
      <span className="ev-top">
        {avatar ? <span className="ev-avatar">{avatar}</span> : null}
        <span className="ev-time">{time}</span>
        {kind === "running" ? (
          <i className="ev-dot" aria-hidden="true" />
        ) : null}
        {Icon ? <Icon size={14} aria-hidden="true" /> : null}
        {line ? <span className="ev-title">{title}</span> : null}
      </span>
      {line ? null : <span className="ev-title">{title}</span>}
      {tags.length > 0 && !line ? (
        <span className="ev-tags">{tags.join(" · ")}</span>
      ) : null}
    </button>
  );
}

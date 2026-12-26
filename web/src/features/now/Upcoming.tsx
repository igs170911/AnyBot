import { CalendarClock } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { type Schedule, scheduleApi } from "../../lib/api/schedule";
import { codedText } from "../../lib/codedText";
import { onServerEvent } from "../../lib/eventStream";
import { whenText } from "../../lib/scheduleRule";
import { StatusPill } from "../../ui/StatusPill";

/** The ones that paused themselves first (they will not run until the person looks), then the nearest. */
export function comingUp(all: Schedule[]): Schedule[] {
  const paused = all.filter((s) => s.paused && s.paused_why !== "");
  const next = all
    .filter((s) => !s.paused && s.next_ms !== null)
    .sort((a, b) => (a.next_ms ?? 0) - (b.next_ms ?? 0));
  return [...paused, ...next];
}

/** 「接下來」 in one line: what runs by itself next, or stopped doing so. Nothing when no workflow has a timer. */
export function Upcoming({ now }: { now: number }) {
  const t = useT();
  const [all, setAll] = useState<Schedule[]>([]);
  useEffect(() => {
    const load = () => {
      const at = Date.now();
      scheduleApi
        .calendar(at, at)
        .then((c) => setAll(c.schedules))
        .catch(() => {});
    };
    load();
    return onServerEvent((ev) => {
      if (ev.kind === "flow.schedule" || ev.kind === "flow.changed") load();
    });
  }, []);
  const next = comingUp(all);
  const first = next[0];
  if (!first) return null;
  const when = first.next_ms === null ? "" : whenText(first.next_ms, now, t);
  return (
    <a className="now-next" href="#/schedule">
      <CalendarClock size={16} aria-hidden="true" />
      <span>
        {[
          t("now.next", { name: first.name }),
          first.paused ? codedText(first.paused_why) : when,
          next.length > 1 && t("now.nextMore", { n: next.length - 1 }),
        ]
          .filter(Boolean)
          .join(" · ")}
      </span>
      {first.paused ? (
        <StatusPill status="wait">{t("now.paused")}</StatusPill>
      ) : null}
    </a>
  );
}

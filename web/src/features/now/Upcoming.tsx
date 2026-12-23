import { CalendarClock } from "lucide-react";
import { useEffect, useState } from "react";
import { ChatFace } from "../../avatar/ChatFace";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { type Schedule, scheduleApi } from "../../lib/api/schedule";
import { codedText } from "../../lib/codedText";
import { onServerEvent } from "../../lib/eventStream";
import { repeatText, whenText } from "../../lib/scheduleRule";
import { ListRow } from "../../ui/ListRow";
import { Section } from "../../ui/Section";
import { StatusPill } from "../../ui/StatusPill";

const SHOWN = 4;

/** The ones that paused themselves first (they will not run until the person looks), then the nearest. */
export function comingUp(all: Schedule[]): Schedule[] {
  const paused = all.filter((s) => s.paused && s.paused_why !== "");
  const next = all
    .filter((s) => !s.paused && s.next_ms !== null)
    .sort((a, b) => (a.next_ms ?? 0) - (b.next_ms ?? 0));
  return [...paused, ...next].slice(0, SHOWN);
}

/** 「接下來」: what runs by itself soon. Nothing when no workflow has a timer. */
export function Upcoming({ bots, now }: { bots: Bot[]; now: number }) {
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
  const shown = comingUp(all);
  if (shown.length === 0) return null;
  return (
    <Section
      title={t("now.next")}
      action={<a href="#/schedule">{t("now.allNext")}</a>}
    >
      <div>
        {shown.map((s) => {
          const bot = bots.find((b) => b.id === s.bot);
          return (
            <ListRow
              key={s.id}
              icon={bot ? undefined : CalendarClock}
              lead={
                bot ? <ChatFace bot={bot} bots={bots} scale={2} /> : undefined
              }
              title={s.name}
              meta={[
                bot?.name,
                repeatText(s.rule, t),
                s.paused && codedText(s.paused_why),
              ]}
              href={`#/automation/${s.id}`}
              status={
                s.paused ? (
                  <StatusPill status="wait">{t("now.paused")}</StatusPill>
                ) : undefined
              }
              time={
                s.paused || s.next_ms === null
                  ? undefined
                  : whenText(s.next_ms, now, t)
              }
            />
          );
        })}
      </div>
    </Section>
  );
}

import { CircleCheck, Search } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { api, type Bot, type Provider } from "../../lib/api";
import { refreshNow, useNow, waitingCount } from "../../lib/nowStore";
import { openPalette } from "../../lib/paletteStore";
import { EmptyState } from "../../ui/EmptyState";
import { ErrorNote } from "../../ui/ErrorNote";
import { IconButton } from "../../ui/IconButton";
import { Page } from "../../ui/Page";
import { Section } from "../../ui/Section";
import { Skeleton } from "../../ui/Skeleton";
import { PHONE, useMedia } from "../../ui/useMedia";
import { AskBox } from "./AskBox";
import {
  type DrawRow,
  FlowItem,
  RecentRow,
  RunningRow,
  WaitingItem,
} from "./NowRows";
import { Upcoming } from "./Upcoming";
import "./now.css";

/** 「等了 4 分鐘」 moves on, and so does how far a running one got. */
const TICK_MS = 30_000;

/**
 * 「現在」: everything that needs the person, across every Bot, on one page: answer it here, see
 * what is being worked on, what just ended and what runs next; or start something new.
 */
export function NowPage({ bots, draw }: { bots: Bot[]; draw: DrawRow }) {
  const t = useT();
  const phone = useMedia(PHONE);
  const { now: data, failed } = useNow();
  const [at, setAt] = useState(() => Date.now());
  const [providers, setProviders] = useState<Provider[]>([]);
  useEffect(() => {
    // a conversation looked at since then is no longer new: that sends no event
    void refreshNow();
    const id = window.setInterval(() => {
      setAt(Date.now());
      void refreshNow();
    }, TICK_MS);
    return () => window.clearInterval(id);
  }, []);
  // a failure names the service it came from
  const broken = data?.recent.some((r) => r.error) ?? false;
  useEffect(() => {
    if (broken)
      api
        .providers()
        .then(setProviders)
        .catch(() => {});
  }, [broken]);
  const now = Math.max(at, Date.now());
  const waits = waitingCount(data);
  const nothing =
    data && waits + data.running.length + data.recent.length === 0;
  return (
    <Page
      title={t("now.title")}
      actions={
        // a computer has the same search at the top of the rail
        phone ? (
          <IconButton
            icon={Search}
            label={t("shell.find.label")}
            onClick={openPalette}
          />
        ) : undefined
      }
    >
      <AskBox bots={bots} />
      {failed ? (
        <ErrorNote text={t("now.failed")} retry={() => void refreshNow()} />
      ) : null}
      {!data && !failed ? <Skeleton /> : null}
      {nothing ? (
        <EmptyState icon={CircleCheck} text={t("now.nothing")} />
      ) : null}
      {data && waits > 0 ? (
        <Section
          look="attention"
          title={t("now.waiting")}
          action={<span>{t("now.count", { n: waits })}</span>}
        >
          <ul>
            {data.waiting.map((w) => (
              <WaitingItem
                key={w.thread_id}
                item={w}
                bots={bots}
                now={now}
                draw={draw}
              />
            ))}
            {data.flows.map((f) => (
              <FlowItem key={f.run_id} item={f} now={now} />
            ))}
          </ul>
        </Section>
      ) : null}
      {data && data.running.length > 0 ? (
        <Section look="list" title={t("now.running")}>
          {data.running.map((r) => (
            <RunningRow key={r.thread_id} item={r} bots={bots} now={now} />
          ))}
        </Section>
      ) : null}
      {data && data.recent.length > 0 ? (
        <Section
          look="list"
          title={t("now.recent")}
          action={<a href="#/activity">{t("now.all")}</a>}
        >
          {data.recent.map((r) => (
            <RecentRow
              key={r.thread_id}
              item={r}
              bots={bots}
              now={now}
              providers={providers}
            />
          ))}
        </Section>
      ) : null}
      <Upcoming bots={bots} now={now} />
    </Page>
  );
}

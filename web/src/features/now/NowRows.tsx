import type { ReactNode } from "react";
import { ChatFace } from "../../avatar/ChatFace";
import { useT } from "../../i18n";
import { durationText } from "../../lib/activityState";
import { api, type Bot, type Provider } from "../../lib/api";
import { flowRunsApi } from "../../lib/api/flowRuns";
import type { NowFlow, NowThread, NowWaiting } from "../../lib/api/now";
import { describeError } from "../../lib/errorPlan";
import { type Decision, loopApi } from "../../lib/loopApi";
import { refreshNow } from "../../lib/nowStore";
import { plainText } from "../../lib/plainText";
import { go } from "../../lib/router";
import { clock } from "../../lib/scheduleRule";
import { Button } from "../../ui/Button";
import { ListRow } from "../../ui/ListRow";
import { StatusPill } from "../../ui/StatusPill";
import { reasonOf, toast } from "../../ui/toastStore";

/** Draws the card a conversation waits at: the same one its chat shows (given by App). */
export type DrawCard = (
  ask: NonNullable<NowWaiting["ask"]>,
  botName: string,
  onDecide: (d: Decision) => void,
) => ReactNode;

/** Do it, say why when it did not work, and read the page again either way. */
export async function act(run: () => Promise<unknown>) {
  try {
    await run();
  } catch (e) {
    toast.problem(reasonOf(e));
  }
  await refreshNow();
}

const href = (th: NowThread) => `#/chat/${th.bot_id}/${th.thread_id}`;
const nameOf = (th: NowThread) => plainText(th.title || th.text);

function Face({ id, bots }: { id: number; bots: Bot[] }) {
  const bot = bots.find((b) => b.id === id);
  return bot ? <ChatFace bot={bot} bots={bots} scale={2} /> : null;
}

/** 「等了 4 分鐘」, for a person: never seconds; 「剛剛」 in the first minute. */
function useSince(now: number, words: "now.waited" | "now.ran") {
  const t = useT();
  return (ms: number) => {
    const min = Math.floor((now - ms) / 60_000);
    if (min < 1) return t("now.justNow");
    const time =
      min < 60 ? t("now.minutes", { n: min }) : durationText(min * 60_000);
    return t(words, { time });
  };
}

export function WaitingItem(props: {
  item: NowWaiting;
  bots: Bot[];
  now: number;
  draw: DrawCard;
}) {
  const t = useT();
  const since = useSince(props.now, "now.waited");
  const { item, bots } = props;
  const who = item.ask?.speaker ?? item.bot_id;
  const name = bots.find((b) => b.id === who)?.name ?? "";
  return (
    <li className="now-item">
      <ListRow
        lead={<Face id={item.bot_id} bots={bots} />}
        title={nameOf(item)}
        meta={[name, since(item.last_ms)]}
        href={href(item)}
        actions={
          <Button
            size="sm"
            variant="ghost"
            className="now-open"
            onClick={() => go(href(item))}
          >
            {t("now.open")}
          </Button>
        }
      />
      {item.ask
        ? props.draw(
            item.ask,
            name,
            (d) => void act(() => loopApi.decide(item.thread_id, d)),
          )
        : null}
    </li>
  );
}

export function FlowItem({ item, now }: { item: NowFlow; now: number }) {
  const t = useT();
  const since = useSince(now, "now.waited");
  const cut = item.state === "interrupted";
  return (
    <li className="now-item">
      <ListRow
        title={cut ? t("now.flowCut") : item.prompt || t("now.flowAsk")}
        meta={[item.name, t("now.flow"), since(item.since_ms)]}
        href={`#/automation/${item.flow_id}`}
        actions={
          <span className="now-actions">
            <Button
              size="sm"
              variant="primary"
              onClick={() =>
                void act(() =>
                  cut
                    ? flowRunsApi.resumeRun(item.run_id)
                    : flowRunsApi.continueRun(item.run_id),
                )
              }
            >
              {t("now.goOn")}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => void act(() => flowRunsApi.stopRun(item.run_id))}
            >
              {t("now.stop")}
            </Button>
          </span>
        }
      />
    </li>
  );
}

export function RunningRow(props: {
  item: NowThread;
  bots: Bot[];
  now: number;
}) {
  const t = useT();
  const since = useSince(props.now, "now.ran");
  const { item, bots } = props;
  return (
    <ListRow
      lead={<Face id={item.bot_id} bots={bots} />}
      title={nameOf(item)}
      meta={[
        bots.find((b) => b.id === item.bot_id)?.name,
        since(item.started_ms),
        item.steps > 0 && t("now.steps", { n: item.steps }),
      ]}
      href={href(item)}
      status={
        item.stuck ? (
          <StatusPill status="wait">{t("now.stuck")}</StatusPill>
        ) : undefined
      }
    />
  );
}

/** One that ended: what came out of it, or why it did not get done and 「重試」. */
export function RecentRow(props: {
  item: NowThread;
  bots: Bot[];
  now: number;
  providers: Provider[];
}) {
  const t = useT();
  const { item, bots } = props;
  const info =
    item.error &&
    describeError(item.error, {
      provider: props.providers.find((p) => p.id === item.error?.provider_id),
      fallback: null,
    });
  const cut = item.status === "interrupted";
  const again = info?.actions.some((a) => a === "retry" || a === "later");
  return (
    <ListRow
      lead={<Face id={item.bot_id} bots={bots} />}
      title={nameOf(item)}
      meta={[
        bots.find((b) => b.id === item.bot_id)?.name,
        info ? info.title : plainText(item.line),
      ]}
      href={href(item)}
      status={
        info ? (
          <StatusPill status="error">{t("now.undone")}</StatusPill>
        ) : undefined
      }
      time={
        info ? undefined : endText(item.ended_ms ?? item.last_ms, props.now)
      }
      actions={
        again ? (
          <Button
            size="sm"
            onClick={() =>
              void act(() =>
                cut
                  ? loopApi.resume(item.thread_id)
                  : api.regenerate(item.thread_id),
              )
            }
          >
            {cut ? t("now.goOn") : t("now.retry")}
          </Button>
        ) : undefined
      }
    />
  );
}

/** Today: the time; before that: the day. */
function endText(ms: number, now: number): string {
  const d = new Date(ms);
  return d.toDateString() === new Date(now).toDateString()
    ? clock(ms)
    : `${d.getMonth() + 1}/${d.getDate()}`;
}

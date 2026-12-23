import { Workflow } from "lucide-react";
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
import { clock } from "../../lib/scheduleRule";
import { Button } from "../../ui/Button";
import { DecideRow } from "../../ui/DecideRow";
import { ListRow } from "../../ui/ListRow";
import { StatusPill } from "../../ui/StatusPill";
import { reasonOf, toast } from "../../ui/toastStore";
import { Working } from "../../ui/Working";

/** What the page tells about a conversation that waits, for whoever draws its row. */
export type WaitingAbout = {
  lead: ReactNode;
  botName: string;
  topic: string;
  since: string;
  href: string;
};

/** Draws the row a conversation waits at; the chat knows how each kind is answered (given by App). */
export type DrawRow = (
  ask: NonNullable<NowWaiting["ask"]>,
  about: WaitingAbout,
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

/** Faces of a list: the picture with its margin is 32px wide. */
export const FACE = 32 / 28;

/** The Bot of a row, its name one hover away where the row does not say it. */
function Face({ id, bots }: { id: number; bots: Bot[] }) {
  const bot = bots.find((b) => b.id === id);
  return bot ? (
    <span
      className="now-face"
      role="img"
      aria-label={bot.name}
      title={bot.name}
    >
      <ChatFace bot={bot} bots={bots} scale={FACE} />
    </span>
  ) : null;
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
  draw: DrawRow;
}) {
  const since = useSince(props.now, "now.waited");
  const { item, bots } = props;
  const who = item.ask?.speaker ?? item.bot_id;
  const about: WaitingAbout = {
    lead: <Face id={item.bot_id} bots={bots} />,
    botName: bots.find((b) => b.id === who)?.name ?? "",
    topic: nameOf(item),
    since: since(item.last_ms),
    href: href(item),
  };
  return (
    <li>
      {item.ask ? (
        props.draw(
          item.ask,
          about,
          (d) => void act(() => loopApi.decide(item.thread_id, d)),
        )
      ) : (
        <DecideRow
          lead={about.lead}
          title={about.topic}
          meta={[about.botName, about.since]}
          href={about.href}
        />
      )}
    </li>
  );
}

export function FlowItem({ item, now }: { item: NowFlow; now: number }) {
  const t = useT();
  const since = useSince(now, "now.waited");
  const cut = item.state === "interrupted";
  return (
    <li>
      <DecideRow
        lead={<Workflow size={20} aria-hidden="true" />}
        title={cut ? t("now.flowCut") : item.prompt || t("now.flowAsk")}
        meta={[item.name, t("now.flow"), since(item.since_ms)]}
        href={`#/automation/${item.flow_id}`}
        answers={
          <>
            <Button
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
              onClick={() => void act(() => flowRunsApi.stopRun(item.run_id))}
            >
              {t("now.stop")}
            </Button>
          </>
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
        // what it said last tells how far it is; until it says something, who it is
        plainText(item.line) || bots.find((b) => b.id === item.bot_id)?.name,
        since(item.started_ms),
      ]}
      href={href(item)}
      status={
        item.stuck ? (
          <StatusPill status="wait">{t("now.stuck")}</StatusPill>
        ) : (
          <Working label={t("now.running")} />
        )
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
      problem={info ? t("now.undone", { why: info.title }) : undefined}
      meta={
        info
          ? undefined
          : [
              plainText(item.line) ||
                bots.find((b) => b.id === item.bot_id)?.name,
            ]
      }
      href={href(item)}
      time={
        info ? undefined : endText(item.ended_ms ?? item.last_ms, props.now)
      }
      actions={
        again ? (
          <Button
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

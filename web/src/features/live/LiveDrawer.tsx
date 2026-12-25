import {
  ExternalLink,
  Globe,
  Monitor,
  MonitorPlay,
  Pin,
  PinOff,
} from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { api } from "../../lib/api";
import { showApi } from "../../lib/api/show";
import { onServerEvent } from "../../lib/eventStream";
import {
  chooseLive,
  closeLive,
  followBot,
  type LivePin,
  pinLive,
  unpinLive,
  useLive,
} from "../../lib/liveStore";
import { machinesApi } from "../../lib/machinesApi";
import { screenWhy } from "../../lib/screenWhy";
import type { LiveSource, ThreadLive } from "../../lib/threadLive";
import { useThreadLive } from "../../lib/useThreadLive";
import { Button } from "../../ui/Button";
import { Drawer } from "../../ui/Drawer";
import { EmptyState } from "../../ui/EmptyState";
import { IconButton } from "../../ui/IconButton";
import { ListRow } from "../../ui/ListRow";
import { Select } from "../../ui/Select";
import { reasonOf, toast } from "../../ui/toastStore";
import { BrowserPane } from "./BrowserPane";
import { ScreenPane } from "./ScreenPane";
import "./live.css";

/**
 * The source to show: the one the person picked (or pinned) if it can be looked at, else the one the Bot used
 * last, else the first that can. A pinned one is never swapped for another.
 */
function shown(
  live: ThreadLive,
  pick: string | null,
  pinned: boolean,
): LiveSource | null {
  const ok = live.sources.filter((s) => s.ok);
  const picked = ok.find((s) => s.id === pick);
  if (picked || pinned) return picked ?? null;
  const last =
    live.current === "screen" && live.screen
      ? `screen:${live.screen.machine.id}`
      : live.current;
  return ok.find((s) => s.id === last) ?? ok[0] ?? null;
}

/** Why a picture cannot be looked at, in words. */
function why(s: LiveSource, t: ReturnType<typeof useT>): string {
  const code = s.reason ?? "";
  if (code === "no_browser" || code === "offline" || code === "no_screen")
    return t(`threads.live.why.${code}`);
  return screenWhy(code, s.params);
}

/** A reason that checking the screen tool again may clear (not "no such thing" or "not connected"). */
function retryable(s: LiveSource): boolean {
  return (
    s.kind === "screen" &&
    !s.ok &&
    !["offline", "no_screen", "no_browser"].includes(s.reason ?? "")
  );
}

function label(s: LiveSource, t: ReturnType<typeof useT>): string {
  return s.kind === "browser"
    ? t("threads.live.title")
    : t("threads.live.screenTitle", { machine: s.machine?.name ?? "" });
}

/** Open one picture of a conversation in a window of its own (for a second screen). */
function inNewWindow(thread: number, source: string) {
  const at = `#/live/${thread}/${encodeURIComponent(source)}`;
  window.open(at, "_blank", "noopener,popup,width=1100,height=760");
}

/** Open a tab of the person's own in the Bot's browser and write down what they do: the picture follows by itself. */
function showInBrowser(thread: number) {
  void showApi.start(thread).catch((e) => toast.failed(reasonOf(e)));
}

/** The name of a conversation, for the title of a pinned picture. */
function useThreadName(thread: number, on: boolean): string {
  const [name, setName] = useState("");
  useEffect(() => {
    if (!on) return;
    let live = true;
    api
      .threadById(thread)
      .then((th) => live && setName(th.title))
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [thread, on]);
  return name;
}

function Panel({ threadId, pin }: { threadId: number; pin: LivePin | null }) {
  const t = useT();
  const { pick } = useLive();
  const [again, setAgain] = useState(0);
  const live = useThreadLive(threadId, again ? `again${again}` : null);
  const now = live ? shown(live, pin ? pin.source : pick, pin !== null) : null;
  const named = useThreadName(threadId, pin !== null);
  // the person's pick holds for this turn only
  useEffect(
    () =>
      onServerEvent((e) => {
        if (e.kind === "turn.ended" && e.thread_id === threadId) followBot();
      }),
    [threadId],
  );
  // a pinned picture says which conversation and which machine it is
  const heading =
    pin && now
      ? t("threads.live.pinnedTitle", {
          what: label(now, t),
          thread: named || String(threadId),
        })
      : undefined;
  const hands = now ? (
    <>
      <IconButton
        className="live-far"
        icon={ExternalLink}
        label={t("threads.live.newWindow")}
        onClick={() => inNewWindow(threadId, now.id)}
      />
      <IconButton
        className={pin ? undefined : "live-far"}
        icon={pin ? PinOff : Pin}
        label={t(pin ? "threads.live.unpin" : "threads.live.pin")}
        aria-pressed={pin !== null}
        onClick={() =>
          pin ? unpinLive() : pinLive({ thread: threadId, source: now.id })
        }
      />
    </>
  ) : null;
  // every picture of the conversation, the ones that cannot be looked at greyed with the reason
  const choose = live ? (
    <Select
      label={t("threads.live.segLabel")}
      value={now?.id ?? ""}
      options={live.sources.map((s) => ({
        value: s.id,
        label: (s.id === now?.id && heading) || label(s, t),
        disabled: !s.ok,
        note: s.ok ? undefined : why(s, t),
      }))}
      placeholder={t("threads.live.pickOne")}
      onChange={chooseLive}
    />
  ) : undefined;
  if (now?.kind === "screen" && now.machine)
    return (
      <ScreenPane
        machine={now.machine.id}
        thread={threadId}
        name={now.machine.name}
        lead={choose}
        tools={hands}
      />
    );
  if (now?.kind === "browser")
    return <BrowserPane threadId={threadId} lead={choose} tools={hands} />;
  return (
    <Drawer
      title={t("threads.live.panel")}
      size="wide"
      tools={hands}
      lead={live && live.sources.length > 1 ? choose : undefined}
      onClose={closeLive}
    >
      {live && live.sources.length > 0 ? (
        <div className="live-sources">
          {live.sources.map((s) => (
            <ListRow
              key={s.id}
              icon={s.kind === "browser" ? Globe : Monitor}
              title={label(s, t)}
              meta={[why(s, t)]}
              actions={
                s.machine && retryable(s) ? (
                  <Button
                    size="sm"
                    onClick={() => {
                      const id = s.machine?.id ?? 0;
                      void machinesApi
                        .screenRetry(id)
                        .catch(() => undefined)
                        .then(() => setAgain((n) => n + 1));
                    }}
                  >
                    {t("threads.live.retry")}
                  </Button>
                ) : s.kind === "browser" ? (
                  <Button size="sm" onClick={() => showInBrowser(threadId)}>
                    {t("threads.live.show.start")}
                  </Button>
                ) : undefined
              }
            />
          ))}
        </div>
      ) : (
        <EmptyState
          icon={MonitorPlay}
          text={t(live ? "threads.live.none" : "threads.live.waiting")}
        />
      )}
    </Drawer>
  );
}

/**
 * The drawer at the right of the chat: the Bot's picture of this conversation, its browser tab or the
 * screen of a machine (it follows the tool the Bot used last, unless the person picked one) (FR-br-13, FR-scr-14).
 * Nothing is opened until it is shown.
 */
export function LiveDrawer({ threadId }: { threadId?: number }) {
  const { open, pin } = useLive();
  // a pinned picture is of the conversation it was pinned in, whichever one is open now
  const thread = pin?.thread ?? threadId;
  return open && thread !== undefined ? (
    <Panel key={thread} threadId={thread} pin={pin} />
  ) : null;
}

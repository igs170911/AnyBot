import { Globe, Monitor, MonitorPlay } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { onServerEvent } from "../../lib/eventStream";
import { chooseLive, closeLive, followBot, useLive } from "../../lib/liveStore";
import { machinesApi } from "../../lib/machinesApi";
import { screenWhy } from "../../lib/screenWhy";
import type { LiveSource, ThreadLive } from "../../lib/threadLive";
import { useThreadLive } from "../../lib/useThreadLive";
import { Button } from "../../ui/Button";
import { Drawer } from "../../ui/Drawer";
import { EmptyState } from "../../ui/EmptyState";
import { ListRow } from "../../ui/ListRow";
import { Select } from "../../ui/Select";
import { BrowserPane } from "./BrowserPane";
import { ScreenPane } from "./ScreenPane";
import "./live.css";

/** The source to show: the one the person picked if it can be looked at, else the one the Bot used last, else the first that can. */
function shown(live: ThreadLive, pick: string | null): LiveSource | null {
  const ok = live.sources.filter((s) => s.ok);
  const picked = ok.find((s) => s.id === pick);
  if (picked) return picked;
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

function Panel({ threadId }: { threadId: number }) {
  const t = useT();
  const { pick } = useLive();
  const [again, setAgain] = useState(0);
  const live = useThreadLive(threadId, again ? `again${again}` : null);
  const now = live ? shown(live, pick) : null;
  // the person's pick holds for this turn only
  useEffect(
    () =>
      onServerEvent((e) => {
        if (e.kind === "turn.ended" && e.thread_id === threadId) followBot();
      }),
    [threadId],
  );
  // every picture of the conversation, the ones that cannot be looked at greyed with the reason
  const switcher = live ? (
    <Select
      label={t("threads.live.segLabel")}
      value={now?.id ?? ""}
      options={live.sources.map((s) => ({
        value: s.id,
        label: label(s, t),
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
        name={now.machine.name}
        switcher={switcher}
      />
    );
  if (now?.kind === "browser")
    return <BrowserPane threadId={threadId} switcher={switcher} />;
  return (
    <Drawer
      title={t("threads.live.panel")}
      size="wide"
      tools={switcher}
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
export function LiveDrawer({ threadId }: { threadId: number }) {
  const { open } = useLive();
  return open ? <Panel key={threadId} threadId={threadId} /> : null;
}

import { MonitorPlay } from "lucide-react";
import { useT } from "../../i18n";
import { chooseLive, closeLive, useLive } from "../../lib/liveStore";
import type { LiveKind, ThreadLive } from "../../lib/threadLive";
import { useThreadLive } from "../../lib/useThreadLive";
import { Drawer } from "../../ui/Drawer";
import { EmptyState } from "../../ui/EmptyState";
import { Segmented } from "../../ui/Segmented";
import { BrowserPane } from "./BrowserPane";
import { ScreenPane } from "./ScreenPane";
import "./live.css";

/** The picture to show: the one asked for if the conversation has it, else the one the Bot used last. */
function shown(live: ThreadLive, want: LiveKind | null): LiveKind | null {
  if (want && live[want]) return want;
  return live.current === "none" ? null : live.current;
}

function Panel({ threadId }: { threadId: number }) {
  const t = useT();
  const { want } = useLive();
  const live = useThreadLive(threadId, null);
  const kind = live ? shown(live, want) : null;
  // both are there: the title bar lets the person look at either; "taking over" works the same on both
  const switcher =
    live?.browser && live.screen ? (
      <Segmented<LiveKind>
        label={t("threads.live.segLabel")}
        value={kind ?? "browser"}
        options={[
          { value: "browser", label: t("threads.live.segBrowser") },
          { value: "screen", label: t("threads.live.segScreen") },
        ]}
        onChange={chooseLive}
      />
    ) : undefined;
  if (kind === "screen" && live?.screen)
    return (
      <ScreenPane
        machine={live.screen.machine.id}
        name={live.screen.machine.name}
        switcher={switcher}
      />
    );
  if (kind === "browser")
    return <BrowserPane threadId={threadId} switcher={switcher} />;
  return (
    <Drawer title={t("threads.live.panel")} size="wide" onClose={closeLive}>
      <EmptyState
        icon={MonitorPlay}
        text={t(live ? "threads.live.none" : "threads.live.waiting")}
      />
    </Drawer>
  );
}

/**
 * The drawer at the right of the chat: the Bot's picture of this conversation, its browser tab or the
 * screen of a machine (the one it used last, or the one picked) (FR-br-13, FR-scr-14).
 * Nothing is opened until it is shown.
 */
export function LiveDrawer({ threadId }: { threadId: number }) {
  const { open } = useLive();
  return open ? <Panel key={threadId} threadId={threadId} /> : null;
}

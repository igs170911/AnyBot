import { MonitorPlay } from "lucide-react";
import { useT } from "../../i18n";
import { closeLive, useLive } from "../../lib/liveStore";
import { useThreadLive } from "../../lib/useThreadLive";
import { Drawer } from "../../ui/Drawer";
import { EmptyState } from "../../ui/EmptyState";
import { BrowserPane } from "./BrowserPane";
import { ScreenPane } from "./ScreenPane";
import "./live.css";

function Panel({ threadId }: { threadId: number }) {
  const t = useT();
  const live = useThreadLive(threadId, null);
  if (live?.kind === "screen" && live.machine)
    return <ScreenPane machine={live.machine.id} name={live.machine.name} />;
  if (live?.kind === "browser") return <BrowserPane threadId={threadId} />;
  return (
    <Drawer title={t("threads.live.panel")} onClose={closeLive}>
      <EmptyState
        icon={MonitorPlay}
        text={t(live ? "threads.live.none" : "threads.live.waiting")}
      />
    </Drawer>
  );
}

/**
 * The drawer at the right of the chat: the Bot's picture of this conversation, its browser tab or the
 * screen of a machine, whichever it used last (FR-br-13, FR-scr-14). Nothing is opened until it is shown.
 */
export function LiveDrawer({ threadId }: { threadId: number }) {
  const open = useLive();
  return open ? <Panel key={threadId} threadId={threadId} /> : null;
}

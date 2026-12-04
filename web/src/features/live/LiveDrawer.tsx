import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { browserLiveApi } from "../../lib/browserLive";
import {
  chooseLive,
  closeLive,
  type LiveKind,
  useLive,
} from "../../lib/liveStore";
import { machinesApi, type ThreadMachines } from "../../lib/machinesApi";
import { Segmented } from "../../ui/Segmented";
import { BrowserPane } from "./BrowserPane";
import { ScreenPane } from "./ScreenPane";
import "./live.css";

function Panel({ threadId }: { threadId: number }) {
  const t = useT();
  const live = useLive();
  const [machines, setMachines] = useState<ThreadMachines | null>(null);
  const [browser, setBrowser] = useState<boolean | null>(null);
  useEffect(() => {
    machinesApi
      .ofThread(threadId)
      .then(setMachines)
      .catch(() => undefined);
    browserLiveApi
      .status(threadId)
      .then((s) => setBrowser(s.live))
      .catch(() => setBrowser(false));
    // another conversation (a new Panel) starts with the drawer shut
    return closeLive;
  }, [threadId]);
  const id = live.machine ?? machines?.current ?? null;
  const machine = machines?.machines.find((m) => m.id === id);
  const hasScreen = machine?.caps?.screen === true;
  // the one shown last, unless only the other one is there
  let kind: LiveKind = live.kind;
  if (kind === "screen" && !hasScreen && browser) kind = "browser";
  if (kind === "browser" && browser === false && hasScreen) kind = "screen";
  const switcher =
    hasScreen && browser ? (
      <Segmented<LiveKind>
        label={t("threads.live.segLabel")}
        value={kind}
        options={[
          { value: "screen", label: t("threads.live.segScreen") },
          { value: "browser", label: t("threads.live.segBrowser") },
        ]}
        onChange={chooseLive}
      />
    ) : null;
  if (kind === "screen" && id !== null)
    return (
      <ScreenPane
        machine={id}
        name={machine?.alias || machine?.name || ""}
        switcher={switcher}
      />
    );
  return <BrowserPane threadId={threadId} switcher={switcher} />;
}

/**
 * The drawer at the right of the chat: the live picture of the Bot's browser tab, or of the screen of
 * the machine the conversation works on (FR-br-13, FR-scr-14). Nothing is opened until it is shown.
 */
export function LiveDrawer({ threadId }: { threadId: number }) {
  const live = useLive();
  return live.open ? <Panel key={threadId} threadId={threadId} /> : null;
}

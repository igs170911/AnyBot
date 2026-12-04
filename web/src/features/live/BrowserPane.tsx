import { Globe } from "lucide-react";
import type { ReactNode } from "react";
import { useT } from "../../i18n";
import {
  browserLiveApi,
  browserLivePath,
  type LiveState,
} from "../../lib/browserLive";
import { closeLive } from "../../lib/liveStore";
import { useLiveView } from "../../lib/useLiveView";
import { Drawer } from "../../ui/Drawer";
import { EmptyState } from "../../ui/EmptyState";
import { Shot } from "./Shot";
import { Takeover } from "./Takeover";

/** 「Bot 的瀏覽器」: the live picture of the tab the Bot works in. */
export function BrowserPane({
  threadId,
  switcher,
}: {
  threadId: number;
  switcher?: ReactNode;
}) {
  const t = useT();
  const view = useLiveView<LiveState>(browserLivePath(threadId));
  const state: LiveState = view.state ?? { live: false };
  const frame = state.live ? view.frame : null;
  const taken = state.taken === true;
  return (
    <Drawer
      title={t("threads.live.title")}
      size="wide"
      tools={switcher}
      onClose={closeLive}
      foot={
        state.live && taken ? (
          <Takeover take={(on) => browserLiveApi.take(threadId, on)} />
        ) : undefined
      }
    >
      {state.live ? (
        <>
          <p className="live-where" title={state.url}>
            {state.title || state.url}
          </p>
          {frame ? (
            <Shot
              frame={frame}
              taken={taken}
              alt={t("threads.live.alt")}
              driveLabel={t("threads.live.driveLabel")}
              take={() => browserLiveApi.take(threadId, true)}
              send={view.send}
            />
          ) : (
            <EmptyState icon={Globe} text={t("threads.live.waiting")} />
          )}
        </>
      ) : (
        <EmptyState icon={Globe} text={t("threads.live.none")} />
      )}
    </Drawer>
  );
}

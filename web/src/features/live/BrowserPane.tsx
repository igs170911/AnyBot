import { Globe } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { useT } from "../../i18n";
import {
  browserLiveApi,
  type LiveFrame,
  type LiveState,
  watchBrowser,
} from "../../lib/browserLive";
import { closeLive } from "../../lib/liveStore";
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
  const [state, setState] = useState<LiveState>({ live: false });
  const [frame, setFrame] = useState<LiveFrame | null>(null);
  useEffect(
    () =>
      watchBrowser(threadId, {
        state: (s) => {
          setState(s);
          if (!s.live) setFrame(null);
        },
        frame: setFrame,
      }),
    [threadId],
  );
  const taken = state.taken === true;
  return (
    <Drawer
      title={t("threads.live.title")}
      size="wide"
      tools={switcher}
      onClose={closeLive}
      foot={
        state.live ? (
          <Takeover
            taken={taken}
            take={(on) => browserLiveApi.take(threadId, on)}
          />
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
              send={(input) => browserLiveApi.send(threadId, input)}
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

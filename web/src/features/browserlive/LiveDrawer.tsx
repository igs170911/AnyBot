import { Globe } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import {
  type LiveFrame,
  type LiveState,
  watchBrowser,
} from "../../lib/browserLive";
import {
  closeBrowserLive,
  useBrowserLiveOpen,
} from "../../lib/browserLiveStore";
import { Drawer } from "../../ui/Drawer";
import { EmptyState } from "../../ui/EmptyState";
import "./live.css";

function Panel({ threadId }: { threadId: number }) {
  const t = useT();
  const [state, setState] = useState<LiveState>({ live: false });
  const [frame, setFrame] = useState<LiveFrame | null>(null);
  useEffect(() => {
    const stop = watchBrowser(threadId, {
      state: (s) => {
        setState(s);
        if (!s.live) setFrame(null);
      },
      frame: setFrame,
    });
    // another conversation (a new Panel) starts with the drawer shut
    return () => {
      stop();
      closeBrowserLive();
    };
  }, [threadId]);
  return (
    <Drawer title={t("threads.live.title")} onClose={closeBrowserLive}>
      {state.live ? (
        <>
          <p className="live-where" title={state.url}>
            {state.title || state.url}
          </p>
          {frame ? (
            <img
              className="live-shot"
              alt={t("threads.live.alt")}
              src={`data:image/jpeg;base64,${frame.data}`}
              width={frame.w || undefined}
              height={frame.h || undefined}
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

/** 「Bot 的瀏覽器」: the live picture of the tab the Bot works in, drawn at the right while this conversation's drawer is open. */
export function LiveDrawer({ threadId }: { threadId: number }) {
  const open = useBrowserLiveOpen();
  return open ? <Panel key={threadId} threadId={threadId} /> : null;
}

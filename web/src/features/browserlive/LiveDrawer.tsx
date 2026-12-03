import { Globe, Hand } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import {
  browserLiveApi,
  type LiveFrame,
  type LiveState,
  watchBrowser,
} from "../../lib/browserLive";
import {
  closeBrowserLive,
  useBrowserLiveOpen,
} from "../../lib/browserLiveStore";
import { Button } from "../../ui/Button";
import { Drawer } from "../../ui/Drawer";
import { EmptyState } from "../../ui/EmptyState";
import { StatusPill } from "../../ui/StatusPill";
import { saving } from "../../ui/toastStore";
import { Shot } from "./Shot";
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
  const taken = state.taken === true;
  const foot = state.live ? (
    taken ? (
      <>
        <StatusPill status="running">{t("threads.live.driving")}</StatusPill>
        <Button
          variant="primary"
          onClick={() =>
            void saving(() => browserLiveApi.take(threadId, false))
          }
        >
          {t("threads.live.giveBack")}
        </Button>
      </>
    ) : (
      <Button
        onClick={() => void saving(() => browserLiveApi.take(threadId, true))}
      >
        <Hand size={16} aria-hidden="true" />
        {t("threads.live.takeOver")}
      </Button>
    )
  ) : undefined;
  return (
    <Drawer
      title={t("threads.live.title")}
      onClose={closeBrowserLive}
      foot={foot}
    >
      {state.live ? (
        <>
          <p className="live-where" title={state.url}>
            {state.title || state.url}
          </p>
          {frame ? (
            <Shot threadId={threadId} frame={frame} taken={taken} />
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

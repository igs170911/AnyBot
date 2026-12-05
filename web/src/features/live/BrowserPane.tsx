import { Globe, LogIn } from "lucide-react";
import type { ReactNode } from "react";
import { useT } from "../../i18n";
import {
  browserLiveApi,
  browserLivePath,
  type LiveState,
  openOwnWindow,
} from "../../lib/browserLive";
import { useLiveView } from "../../lib/useLiveView";
import { EmptyState } from "../../ui/EmptyState";
import { BrowserToolbar } from "./BrowserToolbar";
import { Frame } from "./Frame";
import { Shot } from "./Shot";
import { Takeover } from "./Takeover";
import { useDrive } from "./useDrive";

/** 「Bot 的瀏覽器」: the live picture of the tab the Bot works in. */
export function BrowserPane({
  threadId,
  switcher,
  title,
  standalone,
  desktop,
}: {
  threadId: number;
  /** The Bot's browser is on this computer and it has a desktop: 「在我的電腦上開這頁」 is offered (#550). */
  desktop?: boolean;
  switcher?: ReactNode;
  /** Instead of 「Bot 的瀏覽器」. */
  title?: string;
  standalone?: boolean;
}) {
  const t = useT();
  const view = useLiveView<LiveState>(browserLivePath(threadId));
  const state: LiveState = view.state ?? { live: false };
  const frame = state.live ? view.frame : null;
  const taken = state.taken === true;
  // the page is open in the person's own window: closing that window is the hand-back
  const own = !state.live && state.own_window === true;
  const drive = useDrive(
    taken,
    () => browserLiveApi.take(threadId, true),
    view.send,
  );
  return (
    <Frame
      title={title ?? t("threads.live.title")}
      tools={switcher}
      standalone={standalone}
      foot={
        own ? (
          <Takeover own />
        ) : state.live && taken ? (
          <Takeover take={(on) => browserLiveApi.take(threadId, on)} />
        ) : undefined
      }
    >
      {state.live ? (
        <>
          <BrowserToolbar
            state={state}
            drive={drive}
            ownWindow={
              desktop ? () => void openOwnWindow(threadId, false) : undefined
            }
          />
          {frame ? (
            <Shot
              size={frame}
              taken={taken}
              driveLabel={t("threads.live.driveLabel")}
              take={() => browserLiveApi.take(threadId, true)}
              send={view.send}
            >
              <img
                className="live-shot"
                alt={t("threads.live.alt")}
                src={frame.url}
                width={frame.w || undefined}
                height={frame.h || undefined}
                draggable={false}
              />
            </Shot>
          ) : (
            <EmptyState icon={Globe} text={t("threads.live.waiting")} />
          )}
        </>
      ) : (
        <EmptyState
          icon={own ? LogIn : Globe}
          text={t(own ? "threads.live.ownWindowOpen" : "threads.live.none")}
        />
      )}
    </Frame>
  );
}

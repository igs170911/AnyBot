import { Globe } from "lucide-react";
import type { CSSProperties, ReactNode } from "react";
import { useT } from "../../i18n";
import {
  browserLiveApi,
  browserLivePath,
  type LiveState,
} from "../../lib/browserLive";
import { useLiveView } from "../../lib/useLiveView";
import { EmptyState } from "../../ui/EmptyState";
import { BrowserToolbar } from "./BrowserToolbar";
import { Frame } from "./Frame";
import { LiveFoot } from "./LiveFoot";
import { Shot } from "./Shot";
import { useDrive } from "./useDrive";

/** 「Bot 的瀏覽器」: the live picture of the tab the Bot works in. */
export function BrowserPane({
  threadId,
  lead,
  tools,
  title,
  standalone,
}: {
  threadId: number;
  /** The list of pictures, in place of the title. */
  lead?: ReactNode;
  tools?: ReactNode;
  /** Instead of 「Bot 的瀏覽器」. */
  title?: string;
  standalone?: boolean;
}) {
  const t = useT();
  const view = useLiveView<LiveState>(browserLivePath(threadId));
  const state: LiveState = view.state ?? { live: false };
  const frame = state.live ? view.frame : null;
  const taken = state.taken === true;
  const drive = useDrive(
    taken,
    () => browserLiveApi.take(threadId, true),
    view.send,
  );
  return (
    <Frame
      title={title ?? t("threads.live.title")}
      lead={lead}
      tools={tools}
      standalone={standalone}
      foot={
        <LiveFoot
          thread={threadId}
          here={!state.away}
          taken={taken}
          take={(on) => browserLiveApi.take(threadId, on)}
        />
      }
    >
      {state.live ? (
        <>
          <BrowserToolbar state={state} drive={drive} />
          {frame ? (
            <div
              className="live-stage with-bar"
              style={
                frame.w && frame.h
                  ? ({ "--live-ratio": frame.w / frame.h } as CSSProperties)
                  : undefined
              }
            >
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
            </div>
          ) : (
            <EmptyState icon={Globe} text={t("threads.live.waiting")} />
          )}
        </>
      ) : (
        <EmptyState
          icon={Globe}
          text={t(state.away ? "threads.live.none" : "threads.live.show.none")}
        />
      )}
    </Frame>
  );
}

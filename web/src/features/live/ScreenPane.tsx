import { Monitor, RotateCw, ShieldCheck } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useT } from "../../i18n";
import { machinesApi } from "../../lib/machinesApi";
import {
  type ScreenState,
  screenLiveApi,
  screenLivePath,
} from "../../lib/screenLive";
import { screenWhy } from "../../lib/screenWhy";
import { useLiveView } from "../../lib/useLiveView";
import { useScreenVideo } from "../../lib/useScreenVideo";
import { Button } from "../../ui/Button";
import { EmptyState } from "../../ui/EmptyState";
import { saving } from "../../ui/toastStore";
import { Frame } from "./Frame";
import { Shot } from "./Shot";
import { Takeover } from "./Takeover";

/** 「○○ 的螢幕」: the live video of a machine's screen, and the person's hands on it. */
export function ScreenPane({
  machine,
  name,
  switcher,
  title,
  standalone,
  thread,
}: {
  machine: number;
  /** The conversation it is seen for: a Bot working on a desktop of its own is shown there. */
  thread?: number;
  /** The machine's name until the stream says it. */
  name: string;
  switcher?: ReactNode;
  /** Instead of 「○○ 的螢幕」. */
  title?: string;
  standalone?: boolean;
}) {
  const t = useT();
  const [retrying, setRetrying] = useState(false);
  // the socket carries the state and the person's input; the picture is the video
  const { state, send } = useLiveView<ScreenState>(
    screenLivePath(machine, thread),
  );
  const taken = state?.taken === true;
  const shown = state?.machine || name;
  const usable = state?.screen === true && state.ready === true;
  const video = useScreenVideo(machine, usable, thread);
  const macSwitch = state?.code === "mac_permission";
  const retryScreen = () => {
    setRetrying(true);
    void saving(
      () => machinesApi.screenRetry(machine),
      t(macSwitch ? "machines.screenOpenedSettings" : "machines.screenRetried"),
    ).finally(() => setRetrying(false));
  };
  let body: ReactNode;
  if (!state) {
    body = <EmptyState icon={Monitor} text={t("threads.live.waiting")} />;
  } else if (!state.screen) {
    body = <EmptyState icon={Monitor} text={t("threads.live.screenNone")} />;
  } else if (!state.ready) {
    body = (
      <EmptyState
        icon={Monitor}
        text={t("machines.screenNot", {
          why: screenWhy(state.code ?? "", state.params),
        })}
        action={
          <Button size="sm" disabled={retrying} onClick={retryScreen}>
            {macSwitch ? <ShieldCheck size={16} /> : <RotateCw size={16} />}
            {t(
              macSwitch
                ? "machines.screenOpenSettings"
                : "machines.screenRetry",
            )}
          </Button>
        }
      />
    );
  } else {
    body = (
      <>
        {video.size ? null : (
          <EmptyState
            icon={Monitor}
            text={
              video.error ??
              (state.stream_error
                ? t("threads.live.streamFail", {
                    why: screenWhy(state.stream_error),
                  })
                : t("threads.live.waiting"))
            }
          />
        )}
        <div
          className={video.size ? undefined : "live-video-pending"}
          aria-hidden={!video.size}
        >
          <Shot
            size={video.size ?? { w: 0, h: 0 }}
            taken={taken}
            driveLabel={t("threads.live.screenDrive", { machine: shown })}
            take={() => screenLiveApi.take(machine, true)}
            send={send}
          >
            <video
              ref={video.ref}
              className="live-shot"
              aria-label={t("threads.live.screenAlt", { machine: shown })}
              muted
              playsInline
              autoPlay
            />
          </Shot>
        </div>
      </>
    );
  }
  return (
    <Frame
      title={title ?? t("threads.live.screenTitle", { machine: shown })}
      tools={switcher}
      standalone={standalone}
      foot={
        usable && taken ? (
          <Takeover take={(on) => screenLiveApi.take(machine, on)} />
        ) : undefined
      }
    >
      {body}
    </Frame>
  );
}

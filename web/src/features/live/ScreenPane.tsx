import {
  Fullscreen,
  Minimize2,
  Monitor,
  RotateCw,
  ShieldCheck,
} from "lucide-react";
import {
  type CSSProperties,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from "react";
import { useT } from "../../i18n";
import { machinesApi } from "../../lib/machinesApi";
import {
  type ScreenState,
  screenLiveApi,
  screenLivePath,
} from "../../lib/screenLive";
import { useScreenVideo } from "../../lib/screenVideo/useScreenVideo";
import { screenWhy } from "../../lib/screenWhy";
import { useFullscreen } from "../../lib/useFullscreen";
import { useLiveView } from "../../lib/useLiveView";
import { Button } from "../../ui/Button";
import { EmptyState } from "../../ui/EmptyState";
import { IconButton } from "../../ui/IconButton";
import { StatusPill } from "../../ui/StatusPill";
import { saving } from "../../ui/toastStore";
import { TOUCH, useMedia } from "../../ui/useMedia";
import { Frame } from "./Frame";
import { KeysBy, useTypeThere } from "./KeysBy";
import { LiveFoot } from "./LiveFoot";
import { Shot } from "./Shot";
import { useDrive } from "./useDrive";

/** A desktop that is started again is back within this; the last picture stays meanwhile. */
const BACK_WITHIN_MS = 8000;

/** `now`, except that it goes on being true for a while after it stops. */
function useLingering(now: boolean, ms: number) {
  const [held, setHeld] = useState(now);
  useEffect(() => {
    if (now) {
      setHeld(true);
      return;
    }
    const timer = setTimeout(() => setHeld(false), ms);
    return () => clearTimeout(timer);
  }, [now, ms]);
  return now || held;
}

/** Whether a machine is a Mac (its shortcuts are held with Command); only asked for where the pad is shown. */
function useIsMac(machine: number, touch: boolean): boolean {
  const [mac, setMac] = useState(false);
  useEffect(() => {
    if (!touch) return;
    let here = true;
    machinesApi
      .list()
      .then(
        (l) =>
          here &&
          setMac(
            l.machines.find((m) => m.id === machine)?.caps?.os === "macos",
          ),
      )
      .catch(() => undefined);
    return () => {
      here = false;
    };
  }, [machine, touch]);
  return mac;
}

/** 「○○ 的螢幕」: the live video of a machine's screen, and the person's hands on it. */
export function ScreenPane({
  machine,
  name,
  lead,
  tools,
  title,
  standalone,
  thread,
}: {
  machine: number;
  /** The conversation it is seen for: a Bot working on a desktop of its own is shown there. */
  thread?: number;
  /** The machine's name until the stream says it. */
  name: string;
  /** The list of pictures, in place of the title. */
  lead?: ReactNode;
  tools?: ReactNode;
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
  const usable = useLingering(
    state?.screen === true && state.ready === true,
    BACK_WITHIN_MS,
  );
  const video = useScreenVideo(machine, usable, thread);
  const touch = useMedia(TOUCH);
  const mac = useIsMac(machine, touch);
  const [there, setThere] = useTypeThere();
  const take = () => screenLiveApi.take(machine, true);
  const drive = useDrive(taken, take, send);
  const stage = useRef<HTMLDivElement>(null);
  const full = useFullscreen(stage);
  // the keys are the picture's at once, not the button's that was pressed
  const typeThere = () => stage.current?.querySelector("textarea")?.focus();
  // a finger types into the box of its own under the picture
  const keysBy = touch ? null : (
    <KeysBy
      there={there}
      pick={(on) => {
        setThere(on);
        typeThere();
      }}
      next={() => {
        // in line with the keys: what is typed after it is typed after the switch
        drive({ type: "ime" });
        typeThere();
      }}
    />
  );
  const hands = usable ? (
    <LiveFoot
      thread={thread}
      machine={machine}
      here={state?.is_host === true}
      taken={taken}
      take={(on) => screenLiveApi.take(machine, on)}
    />
  ) : undefined;
  /** What is seen is the last picture, not the screen now: the line is being made again, or the desktop is away. */
  const stale =
    video.size !== null && !(video.live && state?.screen && state.ready);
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
  } else if (!usable && !state.screen) {
    body = <EmptyState icon={Monitor} text={t("threads.live.screenNone")} />;
  } else if (!usable) {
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
              state.stream_error
                ? t("threads.live.streamFail", {
                    why: screenWhy(state.stream_error),
                  })
                : (video.error ?? t("threads.live.waiting"))
            }
          />
        )}
        <div
          ref={stage}
          className={
            video.size
              ? `live-stage${touch ? "" : " with-ime"}`
              : "live-video-pending"
          }
          style={
            video.size
              ? ({
                  "--live-ratio": video.size.w / video.size.h,
                } as CSSProperties)
              : undefined
          }
          aria-hidden={!video.size}
        >
          {full.on ? (
            <div className="live-full-bar">
              {keysBy}
              {hands}
              <IconButton
                icon={Minimize2}
                label={t("threads.live.leaveFull")}
                onClick={full.leave}
              />
            </div>
          ) : null}
          <Shot
            whole
            there={there && !touch}
            mac={mac}
            size={video.size ?? { w: 0, h: 0 }}
            taken={taken}
            driveLabel={t("threads.live.screenDrive", { machine: shown })}
            take={take}
            send={send}
          >
            <video
              ref={video.ref}
              className="live-shot"
              style={
                video.size
                  ? { aspectRatio: `${video.size.w} / ${video.size.h}` }
                  : undefined
              }
              aria-label={t("threads.live.screenAlt", { machine: shown })}
              muted
              playsInline
              autoPlay
            />
            <canvas
              ref={video.hold}
              className="live-held"
              hidden={video.size === null || video.live}
            />
            {stale ? (
              <span className="live-stale" role="status">
                <StatusPill status="wait">
                  {t("threads.live.reconnecting")}
                  {state.stream_error
                    ? t("threads.live.reconnectingWhy", {
                        why: screenWhy(state.stream_error),
                      })
                    : null}
                </StatusPill>
              </span>
            ) : null}
          </Shot>
        </div>
        {video.size && !full.on ? keysBy : null}
      </>
    );
  }
  return (
    <Frame
      title={title ?? t("threads.live.screenTitle", { machine: shown })}
      lead={lead}
      tools={
        <>
          {tools}
          {full.can && video.size && usable ? (
            <IconButton
              icon={Fullscreen}
              label={t("threads.live.full")}
              onClick={() => void full.enter().then(typeThere)}
            />
          ) : null}
        </>
      }
      standalone={standalone}
      foot={hands}
    >
      {body}
    </Frame>
  );
}

import { t } from "../../i18n";
import type { Down, Line, LineEvents, Watched } from "./line";
import { canPlayPieces } from "./msePlayer";
import { openRtcLine } from "./rtcLine";
import { openSocketLine } from "./socketLine";

/** How long WebRTC has to get through before the page's own port is used instead. */
const REACH_MS = 1500;
/** The same where the browser cannot play from the socket: there is nothing else to try. */
const REACH_ONLY_MS = 12_000;
/** How long a network WebRTC did not get through is remembered. */
const REMEMBER_MS = 5 * 60_000;
/** The server sends at least one picture a second, changed or not: without one for this long the line is dead. */
const STALL_MS = 4000;
/** The same before the first picture (the screen may have to wake, the encoder to be fetched). */
const FIRST_MS = 8000;
const LOOK_MS = 500;
const RETRY_MS = 1000;
const REFUSED_RETRY_MS = 3000;
/** Chrome shows a 2×2 black picture when a connection ends: smaller than this is no picture. */
const SMALLEST = 16;
const VIDEO_EVENTS = [
  "loadedmetadata",
  "loadeddata",
  "canplay",
  "playing",
  "resize",
] as const;

/** The size of the video as the screen's picture: what a press on it is measured in. */
export type VideoSize = { w: number; h: number };

export type VideoEvents = {
  /** There is a picture, of this size. */
  size: (s: VideoSize) => void;
  /** Whether what is seen is the screen now; not so while the line is made again. */
  live: (on: boolean) => void;
  /** Why there is no picture, for the person; `null`: nothing is wrong. */
  error: (why: string | null) => void;
};

let blockedUntil = 0;
/** For the tests: forget that WebRTC did not get through. */
export const forgetBlocked = () => {
  blockedUntil = 0;
};

/** The last picture of `el` stays in `hold` while a new line is made (the video itself goes blank). */
function keepPicture(el: HTMLVideoElement, hold: HTMLCanvasElement | null) {
  if (!hold || el.videoWidth < SMALLEST) return;
  hold.width = el.videoWidth;
  hold.height = el.videoHeight;
  hold.getContext("2d")?.drawImage(el, 0, 0);
}

/**
 * Play the live video of a machine's screen in `el` until the answer is called. WebRTC is tried first; where it does
 * not get through (a proxy, a tunnel, a firewall) the video comes over the page's own port. A line that breaks or
 * goes quiet is made again by itself.
 */
export function openScreenVideo(
  el: HTMLVideoElement,
  hold: HTMLCanvasElement | null,
  which: Watched,
  on: VideoEvents,
): () => void {
  let over = false;
  let line: Line | undefined;
  let retry: ReturnType<typeof setTimeout> | undefined;
  /** When the last picture came; pictures of a line before do not count. */
  let aliveAt = 0;
  let live = false;
  let viaSocket = false;
  let again = false;
  const pieces = canPlayPieces();
  const first = pieces ? FIRST_MS : 2 * REACH_ONLY_MS;
  const rtc = typeof RTCPeerConnection === "function";

  const setLive = (now: boolean) => {
    if (live === now) return;
    if (!now) keepPicture(el, hold);
    live = now;
    on.live(now);
  };
  const measure = () => {
    if (!line || el.videoWidth < SMALLEST) return;
    aliveAt = Date.now();
    on.error(null);
    on.size({ w: el.videoWidth, h: el.videoHeight });
    setLive(true);
  };
  const later = (ms: number) => {
    clearTimeout(retry);
    retry = setTimeout(start, ms);
  };
  const end = () => {
    setLive(false);
    line?.close();
    line = undefined;
  };
  const down = (d: Down) => {
    if (over) return;
    end();
    switch (d.kind) {
      case "refused":
        on.error(d.why);
        return later(REFUSED_RETRY_MS);
      case "unreachable":
        if (viaSocket || !pieces) {
          // the other way says why, when the server is what refuses
          forgetBlocked();
          if (viaSocket) return later(RETRY_MS);
          on.error(t("threads.live.streamTimeout"));
          return later(REFUSED_RETRY_MS);
        }
        blockedUntil = Date.now() + REMEMBER_MS;
        return start();
      case "dropped":
        return later(RETRY_MS);
      default: {
        const never: never = d;
        return never;
      }
    }
  };
  const start = () => {
    clearTimeout(retry);
    if (over) return;
    aliveAt = Date.now();
    viaSocket = pieces && (!rtc || Date.now() < blockedUntil);
    const events: LineEvents = {
      agreed: () => on.error(null),
      alive: () => {
        aliveAt = Date.now();
      },
      down,
    };
    const watched = { ...which, again };
    again = true;
    line = viaSocket
      ? openSocketLine(el, watched, events)
      : openRtcLine(el, watched, pieces ? REACH_MS : REACH_ONLY_MS, events);
  };
  const look = setInterval(() => {
    if (!line || Date.now() - aliveAt < (live ? STALL_MS : first)) return;
    // a line that never showed anything: the other one next
    if (!live) return down({ kind: "unreachable" });
    end();
    start();
  }, LOOK_MS);
  for (const ev of VIDEO_EVENTS) el.addEventListener(ev, measure);
  start();
  return () => {
    over = true;
    clearTimeout(retry);
    clearInterval(look);
    for (const ev of VIDEO_EVENTS) el.removeEventListener(ev, measure);
    line?.close();
    line = undefined;
    el.srcObject = null;
  };
}

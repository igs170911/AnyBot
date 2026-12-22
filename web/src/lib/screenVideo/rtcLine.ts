import { request } from "../request";
import { videoViewer } from "../screenLive";
import type { Down, Line, LineEvents, Watched } from "./line";

/** How long a connection may be cut before it counts as broken (a moment of bad wireless mends itself). */
const CUT_MS = 2000;
/** How often the browser is asked whether pictures still come. */
const COUNT_MS = 500;

/** Pictures decoded so far. */
async function decoded(pc: RTCPeerConnection): Promise<number> {
  let n = 0;
  for (const r of (await pc.getStats()).values())
    if (r.type === "inbound-rtp") n += Number(r.framesDecoded ?? 0);
  return n;
}

/**
 * The video over WebRTC (UDP, receive only): the browser offers, the server answers, and `el` plays the track.
 * When nothing gets through within `reach` ms of the answer it is given up as unreachable.
 */
export function openRtcLine(
  el: HTMLVideoElement,
  { machine, thread, again }: Watched,
  reach: number,
  on: LineEvents,
): Line {
  let over = false;
  let reached = false;
  let cut: ReturnType<typeof setTimeout> | undefined;
  let reachTimer: ReturnType<typeof setTimeout> | undefined;
  const pc = new RTCPeerConnection({ iceServers: [] });
  let seen = 0;
  const count = setInterval(async () => {
    const n = await decoded(pc).catch(() => seen);
    if (over || n <= seen) return;
    seen = n;
    on.alive();
  }, COUNT_MS);
  const close = () => {
    over = true;
    clearInterval(count);
    clearTimeout(cut);
    clearTimeout(reachTimer);
    pc.close();
  };
  const down = (d: Down) => {
    if (over) return;
    close();
    on.down(d);
  };
  const told = (state: string) => {
    if (over) return;
    if (state === "connected" || state === "completed") {
      reached = true;
      clearTimeout(cut);
      cut = undefined;
      clearTimeout(reachTimer);
    } else if (state === "disconnected") {
      cut ??= setTimeout(() => down({ kind: "dropped" }), CUT_MS);
    } else if (state === "failed" || state === "closed") {
      down({ kind: reached ? "dropped" : "unreachable" });
    }
  };
  pc.onconnectionstatechange = () => told(pc.connectionState);
  pc.oniceconnectionstatechange = () => told(pc.iceConnectionState);
  pc.ontrack = (e) => {
    if (over) return;
    // play what arrives as soon as it arrives: the least delay, nothing kept back
    const receiver = e.receiver as RTCRtpReceiver & {
      jitterBufferTarget?: number | null;
    };
    receiver.jitterBufferTarget = 0;
    el.srcObject = e.streams[0] ?? new MediaStream([e.track]);
    el.play()?.catch(() => undefined);
  };
  const connect = async () => {
    pc.addTransceiver("video", { direction: "recvonly" });
    const offer = await pc.createOffer();
    await pc.setLocalDescription(offer);
    const got = await request<{ sdp: string }>(
      "POST",
      `/machines/${machine}/screen/stream${videoViewer(thread, again)}`,
      { sdp: offer.sdp ?? "" },
    );
    if (over) return;
    on.agreed();
    await pc.setRemoteDescription({ type: "answer", sdp: got.sdp });
    if (over || reached) return;
    reachTimer = setTimeout(() => down({ kind: "unreachable" }), reach);
  };
  connect().catch((e) =>
    down({ kind: "refused", why: e instanceof Error ? e.message : String(e) }),
  );
  return { close };
}

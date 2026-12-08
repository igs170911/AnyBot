import { useEffect, useRef, useState } from "react";
import { request } from "./request";
import { screenViewer } from "./screenLive";

/** How long a connection that dropped waits before it is made again. */
const RETRY_MS = 1000;

/** The size of the video as the screen's picture: what a press on it is measured in. */
export type VideoSize = { w: number; h: number };

/**
 * The live video of a machine's screen (WebRTC, receive only): the browser offers, the server answers, and
 * the picture is played in the `<video>` `ref` is on. `on` is whether the screen can be shown at all; a
 * connection that drops is made again. For conversation `thread` a Bot's own desktop is shown when it works on one. `size` is the video's own size once it has a picture.
 */
export function useScreenVideo(machine: number, on: boolean, thread?: number) {
  const ref = useRef<HTMLVideoElement>(null);
  const [size, setSize] = useState<VideoSize | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    setSize(null);
    setError(null);
    const el = ref.current;
    if (!on || !el) return;
    let over = false;
    let retry: ReturnType<typeof setTimeout> | undefined;
    let pc: RTCPeerConnection | undefined;
    const measure = () => {
      if (el.videoWidth) setSize({ w: el.videoWidth, h: el.videoHeight });
    };
    el.addEventListener("loadedmetadata", measure);
    el.addEventListener("resize", measure);
    const connect = async () => {
      const conn = new RTCPeerConnection({ iceServers: [] });
      pc = conn;
      conn.addTransceiver("video", { direction: "recvonly" });
      conn.ontrack = (e) => {
        // play what arrives as soon as it arrives: the least delay, nothing kept back
        const receiver = e.receiver as RTCRtpReceiver & {
          jitterBufferTarget?: number | null;
        };
        receiver.jitterBufferTarget = 0;
        el.srcObject = e.streams[0] ?? new MediaStream([e.track]);
        el.play().catch(() => undefined);
      };
      conn.onconnectionstatechange = () => {
        if (!over && ["failed", "closed"].includes(conn.connectionState)) {
          conn.close();
          retry = setTimeout(() => again(), RETRY_MS);
        }
      };
      const offer = await conn.createOffer();
      await conn.setLocalDescription(offer);
      const got = await request<{ sdp: string }>(
        "POST",
        `/machines/${machine}/screen/stream${screenViewer(thread)}`,
        { sdp: offer.sdp ?? "" },
      );
      if (!over) {
        setError(null);
        await conn.setRemoteDescription({ type: "answer", sdp: got.sdp });
      }
    };
    const again = () => {
      pc?.close();
      connect().catch((err) => {
        if (over) return;
        setError(err instanceof Error ? err.message : String(err));
        retry = setTimeout(() => again(), RETRY_MS * 3);
      });
    };
    again();
    return () => {
      over = true;
      clearTimeout(retry);
      el.removeEventListener("loadedmetadata", measure);
      el.removeEventListener("resize", measure);
      el.srcObject = null;
      pc?.close();
    };
  }, [machine, on, thread]);
  return { ref, size, error };
}

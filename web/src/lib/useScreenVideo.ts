import { useEffect, useRef, useState } from "react";
import { t } from "../i18n";
import { request } from "./request";
import { screenViewer } from "./screenLive";

/** How long a connection that dropped waits before it is made again. */
const RETRY_MS = 1000;
/** How long a negotiated connection may stay without a first frame before telling the user and retrying. */
const CONNECT_TIMEOUT_MS = 12_000;
const VIDEO_EVENTS = [
  "loadedmetadata",
  "loadeddata",
  "canplay",
  "playing",
  "resize",
] as const;

/** The size of the video as the screen's picture: what a press on it is measured in. */
export type VideoSize = { w: number; h: number };

/**
 * The live video of a machine's screen (WebRTC, receive only): the browser offers, the server answers, and
 * the picture is played in the `<video>` `ref` is on. `on` is whether the screen can be shown at all; a
 * connection that drops or stalls is made again. For conversation `thread` a Bot's own desktop is shown when it works on one. `size` is the video's own size once it has a picture.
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
    let hasFrame = false;
    let retry: ReturnType<typeof setTimeout> | undefined;
    let disconnectTimer: ReturnType<typeof setTimeout> | undefined;
    let frameTimer: ReturnType<typeof setTimeout> | undefined;
    let pc: RTCPeerConnection | undefined;
    const clearTimers = () => {
      clearTimeout(retry);
      retry = undefined;
      clearTimeout(disconnectTimer);
      disconnectTimer = undefined;
      clearTimeout(frameTimer);
      frameTimer = undefined;
    };
    const scheduleRetry = (ms: number) => {
      if (over || retry !== undefined) return;
      retry = setTimeout(() => {
        retry = undefined;
        again();
      }, ms);
    };
    const measure = () => {
      if (el.videoWidth) {
        hasFrame = true;
        clearTimeout(frameTimer);
        frameTimer = undefined;
        setError(null);
        setSize({ w: el.videoWidth, h: el.videoHeight });
      }
    };
    for (const ev of VIDEO_EVENTS) el.addEventListener(ev, measure);
    const connect = async () => {
      clearTimers();
      hasFrame = false;
      const conn = new RTCPeerConnection({ iceServers: [] });
      pc = conn;
      conn.addTransceiver("video", { direction: "recvonly" });
      conn.ontrack = (e) => {
        if (over || pc !== conn) return;
        // play what arrives as soon as it arrives: the least delay, nothing kept back
        const receiver = e.receiver as RTCRtpReceiver & {
          jitterBufferTarget?: number | null;
        };
        receiver.jitterBufferTarget = 0;
        el.srcObject = e.streams[0] ?? new MediaStream([e.track]);
        el.play()?.catch(() => undefined);
      };
      const handleState = (state: string) => {
        if (over || pc !== conn) return;
        if (state === "connected" || state === "completed") {
          clearTimeout(disconnectTimer);
          disconnectTimer = undefined;
          return;
        }
        if (state === "disconnected") {
          if (disconnectTimer === undefined) {
            disconnectTimer = setTimeout(() => {
              disconnectTimer = undefined;
              if (over || pc !== conn) return;
              conn.close();
              scheduleRetry(RETRY_MS);
            }, RETRY_MS * 3);
          }
          return;
        }
        if (state === "failed" || state === "closed") {
          clearTimers();
          conn.close();
          scheduleRetry(RETRY_MS);
        }
      };
      conn.onconnectionstatechange = () => handleState(conn.connectionState);
      conn.oniceconnectionstatechange = () =>
        handleState(conn.iceConnectionState);
      const offer = await conn.createOffer();
      await conn.setLocalDescription(offer);
      const got = await request<{ sdp: string }>(
        "POST",
        `/machines/${machine}/screen/stream${screenViewer(thread)}`,
        { sdp: offer.sdp ?? "" },
      );
      if (over || pc !== conn) return;
      setError(null);
      await conn.setRemoteDescription({ type: "answer", sdp: got.sdp });
      if (over || pc !== conn || hasFrame) return;
      frameTimer = setTimeout(() => {
        frameTimer = undefined;
        if (over || pc !== conn || hasFrame) return;
        setError(t("threads.live.streamTimeout"));
        conn.close();
        scheduleRetry(RETRY_MS * 3);
      }, CONNECT_TIMEOUT_MS);
    };
    const again = () => {
      pc?.close();
      connect().catch((err) => {
        if (over) return;
        setError(err instanceof Error ? err.message : String(err));
        scheduleRetry(RETRY_MS * 3);
      });
    };
    again();
    return () => {
      over = true;
      clearTimers();
      for (const ev of VIDEO_EVENTS) el.removeEventListener(ev, measure);
      el.srcObject = null;
      pc?.close();
    };
  }, [machine, on, thread]);
  // Ensure playback resumes when the first frame reveals the video element.
  useEffect(() => {
    const el = ref.current;
    if (size && el?.paused) {
      el.play()?.catch(() => undefined);
    }
  }, [size]);
  return { ref, size, error };
}

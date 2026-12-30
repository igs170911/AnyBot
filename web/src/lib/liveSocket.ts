import type { LiveInput } from "./liveInput";

/** One picture of a live view: an object URL of the JPEG, the size input is given in, and the size of the screen it shows. */
export type LiveFrame = {
  url: string;
  w: number;
  h: number;
  sw: number;
  sh: number;
};

/** An open live view: the person's input goes up it; closing it stops the server looking. */
export type LiveSocket = {
  send: (input: LiveInput) => void;
  close: () => void;
};

/** Bytes before the JPEG of a picture: `w`, `h`, `sw`, `sh`, each a big-endian 16-bit number. */
const HEADER = 8;
/** How long before a dropped socket is opened again. */
const RETRY_MS = 1000;

/** What a binary message says: the picture as an object URL (no base64 string is made), and its sizes. */
export function readFrame(data: ArrayBuffer): LiveFrame | null {
  if (data.byteLength <= HEADER) return null;
  const head = new DataView(data);
  const jpeg = new Blob([data.slice(HEADER)], { type: "image/jpeg" });
  return {
    url: URL.createObjectURL(jpeg),
    w: head.getUint16(0),
    h: head.getUint16(2),
    sw: head.getUint16(4),
    sh: head.getUint16(6),
  };
}

/** What the server tells besides the state: an input that did not go through. */
type Notice = { notice: "input_failed"; code: string };

function isNotice(v: unknown): v is Notice {
  return (
    typeof v === "object" &&
    v !== null &&
    (v as { notice?: unknown }).notice === "input_failed"
  );
}

function parseState<S>(text: string): S | null {
  try {
    return JSON.parse(text) as S;
  } catch {
    return null;
  }
}

/**
 * Open the live view at `path` (`/api/…/live`): one WebSocket, state as text and pictures as binary
 * going down, the person's input going up. It opens again when the line drops, until it is closed.
 */
export function openLiveSocket<S>(
  path: string,
  on: {
    state: (s: S) => void;
    frame: (f: LiveFrame) => void;
    /** An input of the person did not go through: `code` is the server's error code. */
    failed?: (code: string) => void;
    /** The line dropped and will be opened again. */
    closed?: () => void;
  },
): LiveSocket {
  let ws: WebSocket | null = null;
  let closed = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const connect = () => {
    const scheme = location.protocol === "https:" ? "wss:" : "ws:";
    const socket = new WebSocket(`${scheme}//${location.host}${path}`);
    socket.binaryType = "arraybuffer";
    socket.onmessage = (e: MessageEvent<string | ArrayBuffer>) => {
      if (typeof e.data === "string") {
        const s = parseState<S | Notice>(e.data);
        if (isNotice(s)) on.failed?.(s.code);
        else if (s) on.state(s);
        return;
      }
      const f = readFrame(e.data);
      if (f) on.frame(f);
    };
    socket.onclose = () => {
      if (!closed) {
        on.closed?.();
        timer = setTimeout(connect, RETRY_MS);
      }
    };
    ws = socket;
  };
  connect();
  return {
    send: (input) => {
      if (ws?.readyState === WebSocket.OPEN) {
        ws.send(JSON.stringify(input));
      } else if (!closed) {
        on.failed?.("live_disconnected");
      }
    },
    close: () => {
      closed = true;
      clearTimeout(timer);
      ws?.close();
    },
  };
}

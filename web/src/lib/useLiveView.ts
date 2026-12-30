import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "../ui/toastStore";
import { codedText } from "./codedText";
import type { LiveInput } from "./liveInput";
import { type LiveFrame, type LiveSocket, openLiveSocket } from "./liveSocket";

/** At most one 「沒送到」 toast this often, however many inputs failed in a row. */
const FAILED_EVERY_MS = 3000;

/**
 * The live view at `path`: its state, its newest picture (an older one is let go of at once, so a
 * slow page never queues pictures), and `send` for the person's input. Closing the page closes it.
 */
export function useLiveView<S>(path: string | null) {
  const [state, setState] = useState<S | null>(null);
  const [frame, setFrame] = useState<LiveFrame | null>(null);
  const [connected, setConnected] = useState(false);
  const socket = useRef<LiveSocket | null>(null);
  const toldAt = useRef(0);
  useEffect(() => {
    setState(null);
    setFrame((old) => {
      if (old) URL.revokeObjectURL(old.url);
      return null;
    });
    setConnected(false);
    if (!path) return;
    const s = openLiveSocket<S>(path, {
      state: (next) => {
        setConnected(true);
        setState(next);
      },
      frame: (f) => {
        setConnected(true);
        setFrame((old) => {
          if (old) URL.revokeObjectURL(old.url);
          return f;
        });
      },
      closed: () => setConnected(false),
      failed: (code) => {
        const now = Date.now();
        if (now - toldAt.current < FAILED_EVERY_MS) return;
        toldAt.current = now;
        toast.failed(codedText(`@i18n:${JSON.stringify({ code })}`));
      },
    });
    socket.current = s;
    return () => {
      s.close();
      socket.current = null;
      setConnected(false);
      setFrame((old) => {
        if (old) URL.revokeObjectURL(old.url);
        return null;
      });
    };
  }, [path]);
  const send = useCallback(
    (input: LiveInput) => socket.current?.send(input),
    [],
  );
  const clearFrame = useCallback(() => {
    setFrame((old) => {
      if (old) URL.revokeObjectURL(old.url);
      return null;
    });
  }, []);
  return { state, frame, send, clearFrame, connected };
}

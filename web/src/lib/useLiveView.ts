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
  const socket = useRef<LiveSocket | null>(null);
  const toldAt = useRef(0);
  useEffect(() => {
    setState(null);
    setFrame(null);
    if (!path) return;
    const s = openLiveSocket<S>(path, {
      state: setState,
      frame: (f) =>
        setFrame((old) => {
          if (old) URL.revokeObjectURL(old.url);
          return f;
        }),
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
  return { state, frame, send, clearFrame: () => setFrame(null) };
}

import { useCallback, useEffect, useRef, useState } from "react";
import type { LiveInput } from "./liveInput";
import { type LiveFrame, type LiveSocket, openLiveSocket } from "./liveSocket";

/**
 * The live view at `path`: its state, its newest picture (an older one is let go of at once, so a
 * slow page never queues pictures), and `send` for the person's input. Closing the page closes it.
 */
export function useLiveView<S>(path: string | null) {
  const [state, setState] = useState<S | null>(null);
  const [frame, setFrame] = useState<LiveFrame | null>(null);
  const socket = useRef<LiveSocket | null>(null);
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

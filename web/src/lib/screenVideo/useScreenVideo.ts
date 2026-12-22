import { useEffect, useRef, useState } from "react";
import { openScreenVideo, type VideoSize } from "./screenVideo";

/**
 * The live video of a machine's screen, played in the `<video>` `ref` is on. `on` is whether the screen can be shown
 * at all. For conversation `thread` a Bot's own desktop is shown when it works on one. `size` is the video's own size
 * once it has a picture; while `live` is false what is seen is the last picture, kept in the `<canvas>` `hold` is on.
 */
export function useScreenVideo(machine: number, on: boolean, thread?: number) {
  const ref = useRef<HTMLVideoElement>(null);
  const hold = useRef<HTMLCanvasElement>(null);
  const [size, setSize] = useState<VideoSize | null>(null);
  const [live, setLive] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    setSize(null);
    setLive(false);
    setError(null);
    const el = ref.current;
    if (!on || !el) return;
    return openScreenVideo(
      el,
      hold.current,
      { machine, thread },
      { size: setSize, live: setLive, error: setError },
    );
  }, [machine, on, thread]);
  // Ensure playback resumes when the first frame reveals the video element.
  useEffect(() => {
    const el = ref.current;
    if (size && el?.paused) {
      el.play()?.catch(() => undefined);
    }
  }, [size]);
  return { ref, hold, size, live, error };
}
